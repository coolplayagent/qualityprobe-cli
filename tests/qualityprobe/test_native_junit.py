"""Replay Java, GoogleTest, cargo-nextest and Jest producer reports."""
import subprocess
import sys
from pathlib import Path
from xml.etree import ElementTree as ET

import pytest

from test_acceptance import NATIVE, batch, design, run, skill_reference

DATA = Path(__file__).with_name("data") / "native"
# The expected behaviors come from the source tests, not from the report counters.
CASES = {
    "java": [("sample.AdapterTest", "arithmeticPasses()", "PASS"),
             ("sample.AdapterTest", "assertionFails()", "FAIL"),
             ("sample.AdapterTest", "missingDependency()", "MISSING")],
    "gtest": [("AdapterTest", "ArithmeticPasses", "PASS"),
              ("AdapterTest", "AssertionFails", "FAIL"),
              ("AdapterTest", "MissingDependency", "MISSING"),
              ("AdapterTest", "DISABLED_Quarantined", "MISSING")],
    "rust": [("receipt", "receipt::accepts_zero", "PASS"),
             ("receipt", "receipt::rejects_negative", "FAIL")],
    "node": [("receipt accepts zero", "receipt accepts zero", "PASS"),
             ("receipt rejects negative", "receipt rejects negative", "FAIL"),
             ("receipt awaits review", "receipt awaits review", "MISSING")],
}


def bind(project, reports, rows, output):
    plan = project / "plan.tsv"
    plan.write_text("\n".join("\t".join(row) for row in rows), encoding="utf-8")
    return subprocess.run([sys.executable, skill_reference("bind_junit.py"), *reports,
                           "--plan", plan, "--revision", "build-9", "--out", output],
                          capture_output=True, text=True, encoding="utf-8")


@pytest.mark.parametrize("framework", [
    pytest.param("java", marks=pytest.mark.spec("JAVA-01")),
    pytest.param("gtest", marks=pytest.mark.spec("GTEST-01")),
    pytest.param("rust", marks=pytest.mark.spec("RUST-01")),
    pytest.param("node", marks=pytest.mark.spec("JEST-01")),
])
def test_real_report_preserves_case_identity_and_outcome(tmp_path, framework):
    cases = CASES[framework]
    ids = [f"SPEC-{i}" for i in range(len(cases))]
    path = design(tmp_path, *ids)
    output = tmp_path / "bound.xml"
    proc = bind(tmp_path, [DATA / f"{framework}.xml"],
                [(cls, name, spec) for (cls, name, _), spec in zip(cases, ids)], output)
    assert proc.returncode == 0, proc.stderr
    verify = ["verify", "--design", path, "--junit", output, "--revision"]
    assert "revision" in run(tmp_path, *verify, "other-build", code=2)
    live = run(tmp_path, *verify, "build-9", code=1)
    assert live.startswith(f"Coverage: 1/{len(cases)}\nReach: 2/{len(cases)}\n")
    for (cls, name, status), spec in zip(cases, ids):
        block = live.split(f"{status}\t{spec}\t")[1].splitlines()
        assert block[2].endswith(f"native-0.xml {cls}::{name}")
    assert run(tmp_path, "coverage", "--design", path, code=1) == live


@pytest.mark.spec("NATIVE-01")
def test_distinct_class_and_case_pairs_survive_native_import(tmp_path):
    pairs = [("ledger", "refund::zero"), ("ledger::refund", "zero")]
    path = design(tmp_path, "REFUND")
    suite = ET.Element("testsuite", tests="2")
    for cls, name in pairs:
        ET.SubElement(suite, "testcase", classname=cls, name=name)
    original = tmp_path / "original.xml"
    ET.ElementTree(suite).write(original, encoding="utf-8")
    output = tmp_path / "bound.xml"
    proc = bind(tmp_path, [original], [(cls, name, "REFUND") for cls, name in pairs], output)
    assert proc.returncode == 0, proc.stderr
    live = run(tmp_path, "verify", "--design", path, "--junit", output, "--revision", "build-9")
    assert live.startswith("Coverage: 1/1\nReach: 1/1\n")
    assert [line.strip() for line in live.splitlines() if "native-0.xml" in line] == [
        'pass\tnative-0.xml ("ledger", "refund::zero")',
        'pass\tnative-0.xml ("ledger::refund", "zero")',
    ]
    assert run(tmp_path, "coverage", "--design", path) == live


@pytest.mark.spec("NATIVE-02")
def test_combined_reports_require_a_complete_unique_plan(tmp_path):
    java, rust = DATA / "java.xml", DATA / "rust.xml"
    rows = [(cls, name) for cls, name, _ in CASES["java"] + CASES["rust"]]
    output = tmp_path / "bound.xml"
    # Include unbound cases and share a single case without inflating collected.
    rows[0] += ("A", "B")
    proc = bind(tmp_path, [java, rust], rows, output)
    assert proc.returncode == 0, proc.stderr
    path = design(tmp_path, "A", "B")
    live = run(tmp_path, "verify", "--design", path, "--junit", output, "--revision",
               "build-9", "--binding", "shared")
    assert "Coverage: 2/2" in live
    receipt = ET.parse(output).find("./properties/property[@name='qualityprobe.collected']")
    assert receipt.get("value") == "5"
    previous = output.read_bytes()
    for reports, plan, error in [
        ([java, rust], rows[:-1], "unexpected cases"),
        ([java, rust], rows[:-1] + [("receipt", "other")], "missing cases"),
        ([java, rust], rows + [rows[0]], "duplicate plan row"),
        ([java, java], rows, "duplicate testcase"),
        ([output], rows, "already contains"),
    ]:
        proc = bind(tmp_path, reports, plan, output)
        assert proc.returncode == 2 and error in proc.stderr
        assert output.read_bytes() == previous


@pytest.mark.spec("NATIVE-03")
def test_incomplete_native_results_never_count_as_passes(tmp_path):
    source = design(tmp_path, "A")
    xml = tmp_path / "suite.xml"
    command = ["verify", "--design", source, "--junit", xml, "--revision", "build1"]
    xml.write_text(NATIVE, encoding="utf-8")
    assert "PASS\tA" in run(tmp_path, *command)
    for good in ("completed", "passed", "PASS", "success", "Successful"):
        xml.write_text(NATIVE.replace("<testcase ", f'<testcase result="{good}" '), encoding="utf-8")
        assert "PASS\tA" in run(tmp_path, *command)
    stored = batch(tmp_path)
    for bad in ("skipped", "suppressed", "failed", "unknown", ""):
        xml.write_text(NATIVE.replace("<testcase ", f'<testcase status="run" result="{bad}" '),
                       encoding="utf-8")
        diagnostic = run(tmp_path, *command, code=2)
        assert "receipt" in diagnostic and "result" in diagnostic
        assert batch(tmp_path) == stored
    assert "PASS\tA" in run(tmp_path, "coverage", "--design", source)
    for attribute, node, status in [("skipped", "skipped", "MISSING"),
                                    ("suppressed", "skipped", "MISSING"),
                                    ("completed", "failure", "FAIL"), ("failed", "failure", "FAIL")]:
        document = NATIVE.replace("<testcase ", f'<testcase result="{attribute}" ')
        xml.write_text(document.replace("</testcase>", f"<{node}/></testcase>"), encoding="utf-8")
        live = run(tmp_path, *command, code=1)
        assert f"{status}\tA" in live
        assert run(tmp_path, "coverage", "--design", source, code=1) == live
