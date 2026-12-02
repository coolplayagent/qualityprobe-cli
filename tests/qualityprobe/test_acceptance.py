"""Run the shipped binary from an independent consumer project."""
import os
import re
import subprocess
import sys
from pathlib import Path

import pytest
from hypothesis import given, settings, strategies as st


def run(project, *args, code=0, isolated=False):
    env = dict(os.environ, QUALITYPROBE_PYTHON=sys.executable)
    if isolated:
        env["PATH"] = str(project / "empty-path")
    binary = os.environ["QUALITYPROBE_CLI"]
    proc = subprocess.run([binary, *args], cwd=project, env=env, text=True,
                          encoding="utf-8", capture_output=True)
    assert proc.returncode == code, (args, proc.stdout, proc.stderr)
    return proc.stdout if code != 2 else proc.stderr


def design(project, *ids):
    path = project / "design.spec.md"
    text = ("# Product\n\n## Behaviour\n\n<!-- qualityprobe:requirements -->\n\n"
            "| ID | Module | Description |\n|---|---|---|\n")
    path.write_text(text + "".join(f"| {i} | product | Accept {i} |\n" for i in ids),
                    encoding="utf-8")
    run(project, "specs", "export", path.name, "--output", ".ai/specs.tsv")
    return path


def batch(project):
    row = (project / ".ai/evidence.tsv").read_text().splitlines()[1]
    return project / ".ai" / row.split("\t")[0]


@pytest.mark.spec("SPEC-01", "SPEC-02", "SPEC-03")
def test_export_and_check(tmp_path):
    path = design(tmp_path, "A", "B")
    original = path.read_text()
    path.write_text(original + "\n```md\n<!-- qualityprobe:requirements -->\n```\n")
    text = run(tmp_path, "specs", "export", ".")
    assert text.splitlines()[1:] == [
        f"{i}\tdesign.spec.md\tProduct / Behaviour\tproduct\tAccept {i}" for i in ("A", "B")]
    path.write_text(original.replace("| B |", "| C |").replace("Accept A", "Change A"))
    error = run(tmp_path, "specs", "check", ".", ".ai/specs.tsv", code=2)
    assert all(i in error for i in ("A: description", "B: not declared", "C: missing"))
    for invalid in (original.replace("| B |", "| A |"), original.replace("Accept A", ""),
                    original.split("| ID")[0], original[original.index("<!--"):]):
        path.write_text(invalid)
        run(tmp_path, "specs", "export", ".", code=2)


@pytest.mark.spec("RUN-01", "DIST-01")
def test_python_property_distinguishes_a_real_mutant(tmp_path):
    design(tmp_path, "REFUND")
    tests = tmp_path / "tests/qualityprobe"
    tests.mkdir(parents=True)
    (tests / "test_refund.py").write_text("""
import pytest, subprocess, sys
from hypothesis import given, settings, strategies as st

@pytest.mark.spec("REFUND")
@settings(max_examples=8, deadline=None, derandomize=True)
@given(st.integers(0, 20))
def test_never_refund_more_than_paid(extra):
    actual = subprocess.check_output([sys.executable, "refund.py", str(10+extra)], text=True)
    assert int(actual) <= 10
""")
    product = tmp_path / "refund.py"
    product.write_text("import sys\nprint(min(10, int(sys.argv[1])))\n")
    verify = ["verify", "--design", "design.spec.md"]
    good = run(tmp_path, *verify, isolated=True)
    assert good.startswith("Coverage: 1/1\nReach: 1/1")
    product.write_text("import sys\nprint(int(sys.argv[1]))\n")
    bad = run(tmp_path, *verify, code=1, isolated=True)
    assert bad.startswith("Coverage: 0/1\nReach: 1/1")
    assert "FAIL\tREFUND" in bad
    log = (batch(tmp_path) / "pytest.log").read_text(encoding="utf-8")
    witness = re.search(r"extra=([0-9]+)", log)
    assert witness is not None
    reproduced = subprocess.check_output([sys.executable, str(product), str(10 + int(witness[1]))])
    assert int(reproduced) > 10
    assert run(tmp_path, "coverage", "--design", "design.spec.md", code=1, isolated=True) == bad


NATIVE = """<testsuite name="native" tests="1">
<properties><property name="qualityprobe.revision" value="build1"/>
<property name="qualityprobe.collected" value="1"/></properties>
<testcase name="receipt"><properties><property name="spec_id" value="A"/></properties></testcase>
</testsuite>"""


@pytest.mark.spec("RUN-02", "RUN-03", "COV-02", "AUD-01", "WORK-01")
def test_native_and_python_results_and_archives(tmp_path):
    path = design(tmp_path, "A", "B", "C", "D", "E", "F-Q")
    tests = tmp_path / "tests/qualityprobe"
    tests.mkdir(parents=True)
    (tests / "test_flow.py").write_text("""
import pytest

@pytest.mark.spec("A", "B")
def test_pass(): assert 2 + 2 == 4
@pytest.mark.spec("B", "C")
def test_skip(): pytest.skip("unavailable")
@pytest.mark.spec("D")
def test_error(): raise RuntimeError("service unavailable")
@pytest.mark.spec("E")
def test_placeholder(): pass
@pytest.mark.spec("E")
@pytest.mark.xfail(reason="not implemented")
def test_expected_failure(): assert False
""")
    xml = tmp_path / "native.xml"
    xml.write_text(NATIVE)
    verify = ["verify", "--design", path.name, "--junit", xml.name, "--revision", "build1"]
    accepted = run(tmp_path, *verify, code=1)
    assert accepted.startswith("Coverage: 1/5\nReach: 2/5")
    for status in ("PASS\tA", "MISSING\tB", "MISSING\tC", "MISSING\tD", "MISSING\tE", "PENDING\tF-Q"):
        assert status in accepted
    archived = batch(tmp_path)
    assert run(tmp_path, "coverage", "--design", path.name, code=1) == accepted
    for invalid in [NATIVE.replace("build1", "old"), NATIVE.replace('value="1"', 'value="2"'),
                    NATIVE.replace('value="A"', 'value="UNKNOWN"'),
                    NATIVE.replace('value="A"', 'value="F-Q"'), NATIVE[:-13]]:
        xml.write_text(invalid)
        run(tmp_path, *verify, code=2)
        assert batch(tmp_path) == archived
    xml.write_text(NATIVE.replace('name="receipt"', 'name="receipt" assertions="0"'))
    only_report = tmp_path / "native-only"
    only_report.mkdir()
    design(only_report, "A")
    no_assert = run(only_report, "verify", "--design", ".", "--junit", str(xml),
                    "--revision", "build1", code=1)
    assert no_assert.startswith("Coverage: 0/1\nReach: 0/1")
    xml.write_text(NATIVE)
    assert run(tmp_path, *verify, code=1) == accepted and batch(tmp_path) != archived
    assert (archived / "pytest.log").is_file()
    latest = batch(tmp_path)
    (latest / "native-0.xml").write_text(NATIVE.replace("receipt", "other"))
    run(tmp_path, "coverage", "--design", path.name, code=2)


@pytest.mark.spec("COV-01", "COV-03")
@settings(deadline=None, max_examples=16)
@given(st.lists(st.sampled_from(["A", "B"]), min_size=1), st.booleans())
def test_legacy_evidence_order(ids, failed):
    import tempfile
    with tempfile.TemporaryDirectory() as tmp:
        project = Path(tmp)
        specs = project / "specs.tsv"
        specs.write_bytes(b"A\tFirst\r\nB\tSecond\r\n")
        records = [f"{i}\tcase\t{'fail' if failed and i == 'A' else 'pass'}\r\n" for i in ids]
        count = len(set(ids) - ({"A"} if failed else set()))
        observed = []
        for rows in (records, records[::-1] + records):
            (project / "ev.tsv").write_bytes("".join(rows).encode())
            result = run(project, "coverage", specs.name, "ev.tsv", code=int(count != 2))
            assert result.startswith(f"Coverage: {count}/2\nReach: {len(set(ids))}/2")
            observed.append(result)
        assert observed[0] == observed[1]
        for invalid in (b"A\tOne\nA\tDuplicate\n", b"A\tBroken\rfield\n"):
            specs.write_bytes(invalid)
            run(project, "coverage", specs.name, "ev.tsv", code=2)


@pytest.mark.spec("COV-02", "RUN-03")
def test_ten_specifications_have_two_different_rates(tmp_path):
    path = design(tmp_path, *(f"S{i}" for i in range(10)))
    tests = tmp_path / "tests/qualityprobe"
    tests.mkdir(parents=True)
    # One parameterized function supplies nine named results. S9 is deliberately unbound.
    (tests / "test_limits.py").write_text("""
import pytest

@pytest.mark.parametrize("value", [
    pytest.param(n, marks=pytest.mark.spec(f"S{n}")) for n in range(9)
])
def test_maximum(value):
    assert value <= 6
""")
    text = run(tmp_path, "verify", "--design", path.name, code=1)
    assert text.startswith("Coverage: 7/10\nReach: 9/10\n")
    assert "FAIL\tS7" in text and "FAIL\tS8" in text and "MISSING\tS9" in text
