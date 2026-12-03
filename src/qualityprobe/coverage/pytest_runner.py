"""Embedded pytest collector for qualityprobe-cli. Runs in the consumer's interpreter."""
import csv
import os
import re
import sys
import tempfile
import traceback
import xml.etree.ElementTree as ET
from pathlib import Path

import pytest


def assertion_failure(error):
    # A lazily requested fixture runs inside the call phase. Its setup (including
    # a cached setup exception) still cannot establish a business outcome.
    lookup = pytest.FixtureRequest.getfixturevalue.__code__
    if any(frame.f_code is lookup for frame, _ in traceback.walk_tb(error.__traceback__)):
        return False
    if isinstance(error, (AssertionError, pytest.fail.Exception)):
        return True
    return any(assertion_failure(child) for child in getattr(error, "exceptions", ()))


def xml_text(text):
    # Assertion diagnostics may contain binary output that XML 1.0 cannot encode.
    return re.sub(r"[\x00-\x08\x0b\x0c\x0e-\x1f\ud800-\udfff\ufffe\uffff]",
                  lambda match: ascii(match[0])[1:-1], text)


class Collector:
    def __init__(self, ids, binding):
        self.ids = ids
        self.binding = binding
        self.cases = {}
        self.phases = {}
        self.observed = set()
        self.in_call = None
        self.incomplete = []
        self.classified_failures = set()
        self.reported_failures = set()

    def pytest_configure(self, config):
        config.addinivalue_line("markers", "spec(*ids): confirmed design specification IDs")

    def pytest_collection_modifyitems(self, config, items):
        selected, unrelated = [], []
        for item in items:
            markers = list(item.iter_markers("spec"))
            if not markers:
                unrelated.append(item)
                continue
            ids = set()
            for mark in markers:
                if mark.kwargs or not mark.args:
                    raise pytest.UsageError(f"{item.nodeid}: spec marker requires specification IDs")
                for spec_id in mark.args:
                    if not isinstance(spec_id, str) or spec_id not in self.ids:
                        raise pytest.UsageError(f"{item.nodeid}: unknown or pending spec {spec_id!r}")
                    ids.add(spec_id)
            if self.binding == "single" and len(ids) > 1:
                raise pytest.UsageError(f"{item.nodeid}: multiple spec IDs {sorted(ids)} share one "
                                        "testcase result; split into separately named cases with one spec ID each")
            if item.nodeid in self.cases:
                raise pytest.UsageError(f"duplicate node ID: {item.nodeid}")
            self.cases[item.nodeid] = sorted(ids)
            self.phases[item.nodeid] = {}
            selected.append(item)
        items[:] = selected
        config.hook.pytest_deselected(items=unrelated)

    def pytest_deselected(self, items):
        for item in items:
            if item.get_closest_marker("spec") is not None:
                raise pytest.UsageError(f"partial acceptance run: {item.nodeid} was deselected")

    def pytest_collectreport(self, report):
        if report.failed or report.skipped:
            self.incomplete.append(report.nodeid)

    @pytest.hookimpl(hookwrapper=True)
    def pytest_runtest_call(self, item):
        self.in_call = item.nodeid
        try:
            yield
        finally:
            self.in_call = None

    def pytest_assertion_pass(self, item):
        if self.in_call == item.nodeid:
            self.observed.add(item.nodeid)

    @pytest.hookimpl(hookwrapper=True, tryfirst=True)
    def pytest_fixture_setup(self):
        active = self.in_call
        self.in_call = None
        try:
            yield
        finally:
            self.in_call = active

    @pytest.hookimpl(hookwrapper=True, tryfirst=True)
    def pytest_runtest_logreport(self, report):
        yield
        if report.failed:
            self.reported_failures.add(report.nodeid)

    @pytest.hookimpl(hookwrapper=True, tryfirst=True)
    def pytest_runtest_makereport(self, item, call):
        report = (yield).get_result()
        if report.failed:
            self.classified_failures.add(item.nodeid)
        phases = self.phases[item.nodeid]
        if hasattr(report, "wasxfail") or (
            report.when == "call" and str(report.longrepr).startswith("[XPASS(strict)]")
        ):
            result = "skipped" if self.in_call == item.nodeid else "xfail"
        elif report.skipped:
            result = "skipped"
        elif report.failed:
            business_failure = report.when == "call" and call.excinfo and assertion_failure(call.excinfo.value)
            result = "failure" if business_failure else "error"
        else:
            result = "passed"
        # A subtest and its parent share both nodeid and phase.
        phases.setdefault(report.when, []).append((result, report.longreprtext))

    def write(self, path, revision):
        suite = ET.Element("testsuite", name="pytest", tests=str(len(self.cases)))
        props = ET.SubElement(suite, "properties")
        ET.SubElement(props, "property", name="qualityprobe.revision", value=revision)
        ET.SubElement(props, "property", name="qualityprobe.collected", value=str(len(self.cases)))
        for name, ids in self.cases.items():
            case = ET.SubElement(suite, "testcase", name=name)
            props = ET.SubElement(case, "properties")
            for spec_id in ids:
                ET.SubElement(props, "property", name="spec_id", value=spec_id)
            phases = self.phases[name]
            if "setup" not in phases or "teardown" not in phases:
                raise ValueError(f"incomplete pytest execution: {name}")
            if all(result == "passed" for result, _ in phases["setup"]) and "call" not in phases:
                raise ValueError(f"missing pytest call: {name}")
            outcomes = {}
            for reports in phases.values():
                for result, detail in reports:
                    outcomes.setdefault(result, []).append(detail)
            observed = name in self.observed and "xfail" not in outcomes
            if "xfail" in outcomes:
                outcomes.setdefault("skipped", []).extend(outcomes.pop("xfail"))
            if not observed and outcomes.keys() == {"passed"}:
                outcomes["skipped"] = ["No passing Python assertion observed during the test call"]
            for kind in ("failure", "error", "skipped"):
                if kind in outcomes:
                    ET.SubElement(case, kind).text = xml_text("\n".join(outcomes[kind]))
                    if kind != "failure" and observed:
                        ET.SubElement(props, "property", name="qualityprobe.call", value="passed")
                    if kind == "failure":
                        for other in ("error", "skipped"):
                            if other in outcomes:
                                ET.SubElement(props, "property", name="qualityprobe.incomplete", value=other)
                    break
        ET.ElementTree(suite).write(path, encoding="utf-8", xml_declaration=True)


def main():
    tests, directory, revision = sys.argv[1:]
    directory = Path(directory)
    with (directory / "specs.tsv").open(encoding="utf-8", newline="") as stream:
        collector = Collector({
            row["spec_id"] for row in csv.DictReader(stream, delimiter="\t", quoting=csv.QUOTE_NONE)
            if not row["spec_id"].endswith("-Q") and "【待定" not in row["description"]
        }, (directory / "binding.txt").read_text(encoding="utf-8"))
    # pytest assertion rewrites compiled under other settings must not be reused.
    sys.pycache_prefix = str(directory / "bytecode")
    sys.dont_write_bytecode = True
    cache = Path(os.environ["HYPOTHESIS_STORAGE_DIRECTORY"]).parent / "pytest"
    with tempfile.TemporaryDirectory(prefix="pytest-", dir=directory) as scratch:
        code = pytest.main([
            "-o", "addopts=", "-o", f"cache_dir={cache}", "-o", "enable_assertion_pass_hook=true",
            "--basetemp", scratch, "--color=no", "-q", "--tb=short", "--", tests,
        ], plugins=[collector])
    if code not in (0, 1, 5):
        return code
    if collector.incomplete:
        raise ValueError(f"incomplete pytest collection: {collector.incomplete}")
    if collector.reported_failures != collector.classified_failures:
        raise ValueError("pytest reported failures disagree with classified case results")
    if (code == 5) != (not collector.cases) or (code == 1) != bool(collector.reported_failures):
        raise ValueError("pytest exit status disagrees with collected tests")
    collector.write(directory / "pytest.xml", revision)
    return 0


if __name__ == "__main__":
    sys.exit(main())
