"""Embedded pytest collector for qualityprobe-cli. Runs in the consumer's interpreter."""
import ast
import csv
import os
import re
import sys
import tempfile
import traceback
import xml.etree.ElementTree as ET
from functools import lru_cache
from pathlib import Path

import pytest
from probe_properties import Property, drawing, encode, recheck_inputs, skip_framework_rewrites

try:
    from builtins import BaseExceptionGroup
except ImportError:  # Python < 3.11
    try:
        from exceptiongroup import BaseExceptionGroup
    except ImportError:  # Older versions of pytest may not install the backport.
        BaseExceptionGroup = ()


def is_test_module(item, namespace):
    module = getattr(item, "module", None)
    return module is not None and namespace is vars(module)


# These assertion helpers raise on behalf of their caller. Other pytest
# internals (and the product under test) cannot supply acceptance failures.
PYTEST_EXPECTATIONS = frozenset({
    ("_pytest.raises", "__exit__"), ("_pytest.raises", "raises"),
    ("_pytest.recwarn", "__exit__"), ("_pytest.recwarn", "warns"),
    # Before pytest 8.4 raises() lived in python_api.
    ("_pytest.python_api", "__exit__"), ("_pytest.python_api", "raises"),
    ("_pytest._code.code", "match"),
})


def failure_kinds(item, error, prop=None, sample=None):
    """Preserve both kinds of failure when a single call raises an exception group."""
    # A lazily requested fixture runs inside the call phase. Its setup (including
    # a cached setup exception) still cannot establish a business outcome.
    lookup = pytest.FixtureRequest.getfixturevalue.__code__
    origin = None
    for frame, _ in traceback.walk_tb(error.__traceback__):
        if frame.f_code is lookup:
            return {"error"}
        if prop is not None:
            if frame.f_code is prop.body:
                sample = prop.final_sample(frame)
            elif sample is not None and drawing(frame):
                return {"error"}  # a strategy called by data.draw() inside the test
        module = frame.f_globals.get("__name__")
        if module != "_pytest.outcomes" and (module, frame.f_code.co_name) not in PYTEST_EXPECTATIONS:
            origin = frame.f_globals
    if isinstance(error, BaseExceptionGroup):
        if prop is not None and type(error).__module__ == "hypothesis.errors":
            # A flaky rerun is not a stable business counterexample.
            return {"error"}
        return {kind for child in error.exceptions
                for kind in failure_kinds(item, child, prop, sample)}
    if prop is not None and sample is None:
        return {"error"}  # the generator or executor failed outside the test body
    if isinstance(error, (AssertionError, pytest.fail.Exception)) and is_test_module(item, origin):
        if prop is not None:
            prop.failure(sample, error)
        return {"failure"}
    return {"error"}


@lru_cache(maxsize=512)
def literal_assertion(expression):
    try:
        return isinstance(ast.parse(expression.strip(), mode="eval").body, ast.Constant)
    except SyntaxError:  # A multiline expression may need its original context.
        return False


def from_test_module(item, prop):
    # The public hook receives the active item even for assertions rewritten in
    # imported product modules. Find the caller of the rewrite helper, without
    # relying on a fixed pluggy stack depth or on coincident line numbers.
    frame = sys._getframe(1)
    while frame is not None:
        if frame.f_globals.get("__name__") == "_pytest.assertion.rewrite":
            frame = frame.f_back
            if frame is None or not is_test_module(item, frame.f_globals):
                return False
            if prop is not None:
                while frame is not None and frame.f_code is not prop.body:
                    if drawing(frame):
                        return False
                    frame = frame.f_back
            return True
        frame = frame.f_back
    return False


def xml_text(text):
    # Assertion diagnostics may contain binary output that XML 1.0 cannot encode.
    return re.sub(r"[\x00-\x08\x0b\x0c\x0e-\x1f\ud800-\udfff\ufffe\uffff]",
                  lambda match: ascii(match[0])[1:-1], text)


def bound_ids(item, confirmed, binding):
    ids = set()
    for mark in item.iter_markers("spec"):
        if mark.kwargs or not mark.args:
            raise pytest.UsageError(f"{item.nodeid}: spec marker requires specification IDs")
        for spec_id in mark.args:
            if not isinstance(spec_id, str) or spec_id not in confirmed:
                raise pytest.UsageError(f"{item.nodeid}: unknown or pending spec {spec_id!r}")
            ids.add(spec_id)
    if binding == "single" and len(ids) > 1:
        raise pytest.UsageError(f"{item.nodeid}: multiple spec IDs {sorted(ids)} share one "
                                "testcase result; split into separately named cases with one spec ID each")
    return sorted(ids)


class Case:
    """One collected node, including every subtest and all three pytest phases."""

    def __init__(self, ids, prop):
        self.ids = ids
        self.phases = {}
        self.observed = False
        self.prop = prop

    def record(self, item, call, report, during_call):
        # A subtest and its parent share both node ID and phase.
        phase = self.phases.setdefault(report.when, [])
        if hasattr(report, "wasxfail") or (
            report.when == "call" and str(report.longrepr).startswith("[XPASS(strict)]")
        ):
            result = "skipped" if during_call else "xfail"
        elif report.skipped:
            result = "skipped"
            if self.prop and call.excinfo and report.when == "call":
                for frame, _ in traceback.walk_tb(call.excinfo.value.__traceback__):
                    if frame.f_code is self.prop.body:
                        self.prop.final_sample(frame)
        elif report.failed:
            sample = self.prop.active if self.prop else None
            kinds = (failure_kinds(item, call.excinfo.value, self.prop, sample)
                     if report.when == "call" and call.excinfo else {"error"})
            result = "failure" if "failure" in kinds else "error"
            if len(kinds) > 1:
                phase.append(("error", "Incomplete exception group"))
        else:
            result = "passed"
        phase.append((result, report.longreprtext))
        if self.prop and report.when == "call" and not during_call:
            # Hypothesis can report just one example per failing line. Recover
            # the other explicit comparisons without counting failed draws.
            if result != "xfail":
                self.record_explicit_failures(item, phase, result)
            self.prop.explicit_errors.clear()

    def record_explicit_failures(self, item, phase, result):
        for sample, error in self.prop.explicit_errors:
            if not isinstance(error, (AssertionError, pytest.fail.Exception, BaseExceptionGroup)):
                continue
            kinds = failure_kinds(item, error, self.prop, sample)
            if "failure" in kinds:
                self.prop.explicit_failures.add(encode(sample.arguments))
                if result != "failure":
                    phase.append(("failure", "Business assertion failed in an explicit example"))
                if "error" in kinds and result == "skipped":
                    phase.append(("error", "Incomplete exception group"))

    def outcomes(self, name):
        if "setup" not in self.phases or "teardown" not in self.phases:
            raise ValueError(f"incomplete pytest execution: {name}")
        if "call" not in self.phases and all(result == "passed" for result, _ in self.phases["setup"]):
            raise ValueError(f"missing pytest call: {name}")

        outcomes = {}
        for reports in self.phases.values():
            for result, detail in reports:
                outcomes.setdefault(result, []).append(detail)
        observed = self.observed or (self.prop and self.prop.interrupted_check)
        observed = observed and "xfail" not in outcomes
        if "xfail" in outcomes:
            if self.prop:
                self.prop.verified.clear()
            outcomes.setdefault("skipped", []).extend(outcomes.pop("xfail"))
        if self.prop and self.prop.unchecked:
            outcomes.setdefault("skipped", []).append(
                f"No passing Python assertion in {self.prop.unchecked} property example(s)")
        if self.prop:
            for label, _, status in self.prop.examples():
                if status == "missing":
                    outcomes.setdefault("skipped", []).append(f"Missing required input: {label}")
        if not observed and outcomes.keys() == {"passed"}:
            outcomes["skipped"] = ["No passing Python assertion observed during the test call"]
        return outcomes, observed

    def write(self, suite, name):
        case = ET.SubElement(suite, "testcase", name=name)
        props = ET.SubElement(case, "properties")
        for spec_id in self.ids:
            ET.SubElement(props, "property", name="spec_id", value=spec_id)

        # The importer expects one primary outcome. Keep additional evidence in properties.
        outcomes, observed = self.outcomes(name)
        if self.prop:
            self.prop.write(props, "failure" in outcomes)
        for kind in ("failure", "error", "skipped"):
            if kind not in outcomes:
                continue
            ET.SubElement(case, kind).text = xml_text("\n".join(outcomes[kind]))
            if kind == "failure":
                for other in ("error", "skipped"):
                    if other in outcomes:
                        ET.SubElement(props, "property", name="qualityprobe.incomplete", value=other)
            elif observed:
                ET.SubElement(props, "property", name="qualityprobe.call", value="passed")
            break


class Collector:
    def __init__(self, ids, binding):
        self.ids = ids
        self.binding = binding
        self.cases = {}
        self.in_call = None
        self.incomplete = []
        self.classified_failures = set()
        self.reported_failures = set()
        self.original_cache_prefix = sys.pycache_prefix
        self.recheck = recheck_inputs()

    @pytest.hookimpl(tryfirst=True)
    def pytest_load_initial_conftests(self, early_config):
        skip_framework_rewrites(early_config)

    def pytest_configure(self, config):
        config.addinivalue_line("markers", "spec(*ids): confirmed design specification IDs")
        config.addinivalue_line("markers", "probe_example(label, **kwargs): required @given input")

    def pytest_collection_modifyitems(self, config, items):
        selected, unrelated = [], []
        for item in items:
            ids = bound_ids(item, self.ids, self.binding)
            if not ids:
                unrelated.append(item)
                continue
            if item.nodeid in self.cases:
                raise pytest.UsageError(f"duplicate node ID: {item.nodeid}")
            prop = Property.collect(item, self.recheck.get(item.nodeid, set()))
            self.cases[item.nodeid] = Case(ids, prop)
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

    @pytest.hookimpl(hookwrapper=True, trylast=True)
    def pytest_runtest_call(self, item):
        self.in_call = item.nodeid
        try:
            case = self.cases[item.nodeid]
            if case.prop is not None:
                with case.prop.observe(item, self):
                    yield
                case.observed = case.prop.checked > 0
            else:
                yield
        finally:
            self.in_call = None

    def pytest_assertion_pass(self, item, orig):
        if self.in_call != item.nodeid:
            return
        case = self.cases[item.nodeid]
        prop = case.prop
        if prop is not None:
            if prop.active is None or prop.active.observed:
                return
        elif case.observed:
            return
        if not literal_assertion(orig) and from_test_module(item, prop):
            if prop is not None:
                prop.passed()
            else:
                case.observed = True

    @pytest.hookimpl(trylast=True)
    def pytest_sessionfinish(self):
        # Collection, calls and teardown need isolated rewrites. Reporting plugins
        # can now load their dependencies from the interpreter's ordinary cache.
        sys.pycache_prefix = self.original_cache_prefix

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
        self.cases[item.nodeid].record(item, call, report, self.in_call == item.nodeid)

    def write(self, path, revision):
        suite = ET.Element("testsuite", name="pytest", tests=str(len(self.cases)))
        props = ET.SubElement(suite, "properties")
        ET.SubElement(props, "property", name="qualityprobe.revision", value=revision)
        ET.SubElement(props, "property", name="qualityprobe.collected", value=str(len(self.cases)))
        for name, case in self.cases.items():
            case.write(suite, name)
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
