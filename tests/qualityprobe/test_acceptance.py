"""Run the shipped binary from an independent consumer project."""
import json
import os
import platform
import re
import subprocess
import sys
from pathlib import Path
from runpy import run_path

import pytest
from hypothesis import given, settings, strategies as st


def skill_reference(name):
    binary = Path(os.environ["QUALITYPROBE_CLI"]).resolve()
    if binary.parent.parent.name == "assets":
        skill = binary.parents[2]
    else:
        skill = Path(__file__).resolve().parents[2] / "skills/qualityprobe-cli"
    return skill / "references" / name


def invoke(project, *args, code=0, isolated=False):
    env = dict(os.environ, QUALITYPROBE_PYTHON=sys.executable)
    if isolated:
        env["PATH"] = str(project / "empty-path")
    binary = os.environ["QUALITYPROBE_CLI"]
    proc = subprocess.run([binary, *args], cwd=project, env=env, text=True,
                          encoding="utf-8", capture_output=True)
    assert proc.returncode == code, (args, proc.stdout, proc.stderr)
    return proc


def run(project, *args, code=0, isolated=False):
    proc = invoke(project, *args, code=code, isolated=isolated)
    return proc.stdout if code != 2 else proc.stderr


def design(project, *ids):
    path = project / "design.spec.md"
    text = ("# Product\n\n## Behaviour\n\n<!-- qualityprobe:requirements -->\n\n"
            "| ID | Module | Description |\n|---|---|---|\n")
    path.write_text(text + "".join(f"| {i} | product | Accept {i} |\n" for i in ids),
                    encoding="utf-8")
    run(project, "specs", "export", path.name, "--output", ".ai/qualityprobe/specs.tsv")
    return path


def batch(project):
    row = (project / ".ai/qualityprobe/evidence.tsv").read_text().splitlines()[1]
    return project / ".ai/qualityprobe" / row.split("\t")[0]


@pytest.mark.spec("CLI-01")
def test_standalone_version(tmp_path):
    version = run(tmp_path, "--version", isolated=True)
    assert re.fullmatch(r"qualityprobe-cli \d+\.\d+\.\d+\n", version)
    assert run(tmp_path, "-V", isolated=True) == version
    assert run(tmp_path, "version", isolated=True) == version
    usage = "qualityprobe-cli version"
    assert usage in run(tmp_path, "--help", isolated=True)
    for flag in ("--help", "-h"):
        assert run(tmp_path, "version", flag, isolated=True) == usage + "\n"
    assert usage in run(tmp_path, "version", "extra", code=2, isolated=True)
    assert not list(tmp_path.iterdir())


@pytest.mark.spec("CLI-02")
def test_offline_capabilities(tmp_path):
    raw = run(tmp_path, "capabilities", "--format", "json", isolated=True)
    info = json.loads(raw)
    assert info["schema_version"] == 1
    assert run(tmp_path, "--version") == f"qualityprobe-cli {info['cli_version']}\n"
    machine = platform.machine().lower()
    arch = {"amd64": "x86_64", "arm64": "aarch64"}.get(machine, machine)
    assert info["platform"] == {"os": platform.system().lower(), "architecture": arch}
    ids = info["capabilities"]
    assert isinstance(ids, list) and len(set(ids)) == len(ids)
    assert {"runtime.capabilities.v1", "runtime.version.v1", "specs.export.v1", "specs.check.v1",
            "specs.trace.v1", "specs.trace-lock.v1", "verify.pytest.v1", "verify.run-evidence.v1",
            "verify.junit.v1", "verify.binding.single.v1", "verify.binding.shared.v1",
            "verify.hypothesis.v1", "verify.probe-example.v1", "challenge.counterexamples.v1",
            "coverage.replay.v1", "coverage.evidence.v1", "coverage.legacy-tsv.v1", "challenge.v1", "cases.plan.v1",
            "report.problems-only.v1", "inspect.require-decisions.v1", "challenge.preserve.v1",
            "inspect.baseline.v1", "inspect.implementation.v1", "workspace.artifacts.v1"} <= set(ids)
    human = run(tmp_path, "capabilities", isolated=True)
    assert human == run(tmp_path, "capabilities", "--format", "table")
    assert all(feature in human for feature in ids)
    assert "format" in run(tmp_path, "capabilities", "--format", "invalid", code=2)
    for args, expected in [
        (("cases", "export"), "EVIDENCE.tsv"), (("specs", "trace"), "--check-lock"),
        (("verify",), "--case-plan"), (("coverage",), "--problems-only"),
        (("inspect",), "--implementation"), (("inspect",), "--require-decisions"), (("challenge",), "--preserve"),
    ]:
        usage = run(tmp_path, *args, "--help", isolated=True)
        assert expected in usage and usage == run(tmp_path, *args, "-h", isolated=True)
    assert not list(tmp_path.iterdir())


@pytest.mark.spec("SPEC-01")
def test_export_ignores_example_markers(tmp_path):
    path = design(tmp_path, "A", "B")
    original = path.read_text()
    path.write_text(original + "\n```md\n<!-- qualityprobe:requirements -->\n```\n")
    text = run(tmp_path, "specs", "export", ".")
    assert text.splitlines()[1:] == [
        f"{i}\tdesign.spec.md\tProduct / Behaviour\tproduct\tAccept {i}" for i in ("A", "B")]


@pytest.mark.spec("SPEC-02")
def test_check_detects_drift(tmp_path):
    path = design(tmp_path, "A", "B")
    original = path.read_text()
    path.write_text(original.replace("| B |", "| C |").replace("Accept A", "Change A"))
    error = run(tmp_path, "specs", "check", ".", ".ai/qualityprobe/specs.tsv", code=2)
    assert all(i in error for i in ("A: description", "B: not declared", "C: missing"))


@pytest.mark.spec("SPEC-03")
def test_invalid_requirements_are_rejected(tmp_path):
    path = design(tmp_path, "A", "B")
    original = path.read_text()
    for invalid in (original.replace("| B |", "| A |"), original.replace("Accept A", ""),
                    original.split("| ID")[0], original[original.index("<!--"):]):
        path.write_text(invalid)
        assert run(tmp_path, "specs", "export", ".", code=2).strip()


@pytest.mark.spec("SPEC-10")
def test_export_preserves_every_input_document(tmp_path):
    docs = tmp_path / "docs"
    section = docs / "billing"
    section.mkdir(parents=True)
    source = design(tmp_path, "A").rename(section / "a.spec.md")
    notes = docs / "notes.spec.md"
    notes.write_bytes(b"# Notes without a requirement table\r\n")
    originals = {path: path.read_bytes() for path in (source, notes)}

    for root, target in [(docs, source), (docs, notes), (source, source),
                         (docs, section / ".." / notes.name),
                         (docs, docs / "new" / ".." / notes.name)]:
        error = invoke(tmp_path, "specs", "export", root, "--output", target, code=2)
        assert "overwrite" in error.stderr and not error.stdout
        assert {path: path.read_bytes() for path in originals} == originals

    output = docs / "specs.tsv"
    output.write_bytes(b"old")
    run(tmp_path, "specs", "export", docs, "--output", output)
    assert output.read_text(encoding="utf-8") == run(tmp_path, "specs", "export", docs)
    assert "A\tbilling/a.spec.md\t" in output.read_text(encoding="utf-8")


@pytest.mark.spec("DIST-01")
def test_consumer_without_build_tools(tmp_path):
    path = design(tmp_path, "A")
    tests = tmp_path / "test_installed.py"
    tests.write_text('import pytest\n@pytest.mark.spec("A")\ndef test_value(): assert 4 == 2 + 2\n')
    text = run(tmp_path, "verify", "--design", path.name, "--tests", tests.name, isolated=True)
    assert "PASS\tA" in text


@pytest.mark.spec("RUN-01")
def test_python_property_distinguishes_a_real_mutant(tmp_path):
    design(tmp_path, "REFUND")
    tests = tmp_path / ".ai/qualityprobe/tests"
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


def export_guide_example(project, guide_name):
    guide = skill_reference(guide_name).read_text(encoding="utf-8")
    example = guide.split("~~~markdown\n", 1)[1].split("\n~~~", 1)[0]
    path = project / ".ai/qualityprobe/design" / (Path(guide_name).stem + ".spec.md")
    path.parent.mkdir(parents=True)
    path.write_text(example, encoding="utf-8")
    specs = ".ai/qualityprobe/specs.tsv"
    run(project, "specs", "export", str(path), "--output", specs)
    run(project, "specs", "check", str(path), specs)
    return path


@pytest.mark.spec("SPEC-05")
def test_pause_example_exposes_untested_state(tmp_path):
    path = export_guide_example(tmp_path, "fe-wiki-review.md")

    # The native report supplies evidence only for the response code.
    (tmp_path / "response.xml").write_text(
        NATIVE.replace('name="receipt"', 'name="returns_204"').replace('value="A"', 'value="PAUSE-07"'))
    live = run(tmp_path, "verify", "--design", str(path), "--junit", "response.xml",
               "--revision", "build1", code=1)
    assert re.search(r"^PASS\tPAUSE-07\t[^\n]*204", live, re.MULTILINE)
    assert re.search(r"^MISSING\tPAUSE-08\t[^\n]*remains paused", live, re.MULTILINE)
    assert run(tmp_path, "coverage", "--design", str(path), code=1) == live


@pytest.mark.spec("SPEC-06")
def test_development_baseline_separates_contract_from_observed_change(tmp_path):
    path = export_guide_example(tmp_path, "change-baseline.md")
    (tmp_path / "write.xml").write_text(NATIVE.replace('value="A"', 'value="EXP-02"'))
    live = run(tmp_path, "verify", "--design", str(path), "--junit", "write.xml",
               "--revision", "build1", code=1)
    assert live.startswith("Coverage: 1/2\nReach: 1/2\n")
    assert re.search(r"^MISSING\tEXP-01\t[^\n]*header", live, re.MULTILINE)
    assert re.search(r"^PASS\tEXP-02\t[^\n]*nonzero", live, re.MULTILINE)
    assert re.search(r"^PENDING\tEXP-03-Q\t[^\n]*line ending", live, re.MULTILINE)
    assert run(tmp_path, "coverage", "--design", str(path), code=1) == live


@pytest.mark.spec("IMPL-07")
def test_refund_review_exposes_a_missed_boundary_and_side_effect(tmp_path):
    guide = skill_reference("implementation-review.md").read_text(encoding="utf-8")
    work = tmp_path / ".ai/qualityprobe/refund-demo"
    (work / "tests").mkdir(parents=True)
    names = ("refund.spec.md", "refund.py", "implementation.tsv", "implementation-map.tsv")
    blocks = re.findall(r"```(?:markdown|python|tsv)\n(.*?)```", guide, re.S)
    assert len(blocks) == len(names)
    for name, text in zip(names, blocks):
        (work / name).write_text(text, encoding="utf-8")
    # Verify the shipped example itself. Its consumer tests deliberately overlook this effect.
    refund = run_path(str(work / "refund.py"))["refund"]
    events = []
    assert refund(100, events) == "accepted"
    assert events == ["notify"]
    tests = work / "tests/test_refund.py"
    initial = guide.split("<<'PY'\n", 1)[1].split("\nPY\n", 1)[0]
    tests.write_text(initial, encoding="utf-8")
    design = work / names[0]
    run(tmp_path, "specs", "export", design, "--output", work / "specs.tsv")
    verify = ["verify", "--design", design, "--revision", "demo-1", "--artifacts", work]
    first = invoke(tmp_path, *verify)
    assert "Coverage: 2/2\nReach: 2/2" in first.stdout
    assert "::test_below" in first.stdout and "::test_above" in first.stdout
    evidence = work / re.search(r"^Run evidence: (.+)$", first.stderr, re.M)[1]
    result = run(tmp_path, "inspect", design, design, "--revision", "demo-1", "--evidence", evidence,
                 "--implementation", work / names[2], "--mapping", work / names[3], "--code-root", work, code=1)
    assert "IMPLEMENTATION_CONFLICT\tB3\tREF-02\trefund.py:L2" in result
    assert "UNMAPPED_BEHAVIOR\tB4\t-\trefund.py:L4" in result and "Coverage: 2/2" in result

    tests.write_text(initial + """

@pytest.mark.spec("REF-02")
def test_boundary():
    assert refund(100, []) == "rejected"
""", encoding="utf-8")
    second = run(tmp_path, *verify, code=1)
    assert "Coverage: 1/2\nReach: 2/2" in second and "FAIL\tREF-02" in second
    assert "test_boundary" in second
    assert run(tmp_path, "coverage", "--design", design, "--artifacts", work, code=1) == second
    assert "Coverage: 2/2" in run(tmp_path, "coverage", "--design", design, "--evidence", evidence)


@pytest.fixture
def mixed_batch(tmp_path):
    path = design(tmp_path, "A", "B", "C", "D", "E", "F-Q")
    tests = tmp_path / ".ai/qualityprobe/tests"
    tests.mkdir(parents=True)
    (tests / "test_flow.py").write_text("""
import pytest

@pytest.mark.spec("B")
def test_pass(): assert 2 + 2 == 4
@pytest.mark.parametrize("value", [pytest.param(1, marks=pytest.mark.spec("B")),
                                   pytest.param(2, marks=pytest.mark.spec("C"))])
def test_skip(value): pytest.skip("unavailable")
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
    return accepted, verify


@pytest.mark.spec("RUN-03")
def test_skipped_empty_and_error_cases_are_not_passes(mixed_batch):
    accepted, _ = mixed_batch
    assert accepted.startswith("Coverage: 1/5\nReach: 2/5")
    for status in ("PASS\tA", "MISSING\tB", "MISSING\tC", "MISSING\tD", "MISSING\tE", "PENDING\tF-Q"):
        assert status in accepted


@pytest.mark.spec("RUN-02")
def test_native_report_receipts_and_bindings(tmp_path):
    path = design(tmp_path, "A", "F-Q")
    xml = tmp_path / "native.xml"
    verify = ["verify", "--design", path.name, "--junit", xml.name, "--revision", "build1"]
    for invalid in [NATIVE.replace("build1", "old"), NATIVE.replace('value="1"', 'value="2"'),
                    NATIVE.replace('value="A"', 'value="UNKNOWN"'),
                    NATIVE.replace('value="A"', 'value="F-Q"'), NATIVE[:-13]]:
        xml.write_text(invalid)
        assert run(tmp_path, *verify, code=2).strip()
    xml.write_text(NATIVE.replace('name="receipt"', 'name="receipt" assertions="0"'))
    only_report = tmp_path / "native-only"
    only_report.mkdir()
    design(only_report, "A")
    no_assert = run(only_report, "verify", "--design", ".", "--junit", str(xml),
                    "--revision", "build1", code=1)
    assert no_assert.startswith("Coverage: 0/1\nReach: 0/1")


@pytest.mark.spec("WORK-01")
def test_publication_preserves_last_complete_batch(tmp_path, mixed_batch):
    accepted, verify = mixed_batch
    archived = batch(tmp_path)
    xml = tmp_path / "native.xml"
    xml.write_text(NATIVE.replace("build1", "old"))
    run(tmp_path, *verify, code=2)
    assert batch(tmp_path) == archived
    xml.write_text(NATIVE)
    assert run(tmp_path, *verify, code=1) == accepted and batch(tmp_path) != archived
    assert (archived / "pytest.log").is_file()


@pytest.mark.spec("AUD-01")
def test_offline_replay_rechecks_original_sources(tmp_path, mixed_batch):
    accepted, _ = mixed_batch
    assert run(tmp_path, "coverage", "--design", "design.spec.md", code=1) == accepted
    latest = batch(tmp_path)
    (latest / "native-0.xml").write_text(NATIVE.replace("receipt", "other"))
    assert "checksum" in run(tmp_path, "coverage", "--design", ".", code=2)


@pytest.mark.spec("COV-01")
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


@pytest.mark.spec("COV-03")
def test_legacy_crlf_and_invalid_records(tmp_path):
    specs = tmp_path / "specs.tsv"
    specs.write_bytes(b"A\tFirst\r\n")
    (tmp_path / "ev.tsv").write_bytes(b"A\tcase\tpass\r\n")
    assert "PASS\tA" in run(tmp_path, "coverage", specs.name, "ev.tsv")
    for invalid in (b"A\tOne\nA\tDuplicate\n", b"A\tBroken\rfield\n"):
        specs.write_bytes(invalid)
        assert run(tmp_path, "coverage", specs.name, "ev.tsv", code=2).strip()


@pytest.mark.spec("COV-02")
def test_ten_specifications_have_two_different_rates(tmp_path):
    path = design(tmp_path, *(f"S{i}" for i in range(10)))
    tests = tmp_path / ".ai/qualityprobe/tests"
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


@pytest.mark.spec("RUN-04")
def test_shared_result_requires_explicit_compatibility(tmp_path):
    path = design(tmp_path, "A", "B")
    tests = tmp_path / ".ai/qualityprobe/tests"
    tests.mkdir()
    case = tests / "test_caps.py"
    case.write_text('import pytest\n@pytest.mark.spec("A", "B")\n'
                    'def test_cap(): assert 0 <= 100\n')
    verify = ["verify", "--design", path.name]
    shared = run(tmp_path, *verify, "--binding", "shared")
    assert shared.startswith("Coverage: 2/2") and "Binding: shared" in shared
    previous = batch(tmp_path)
    error = run(tmp_path, *verify, code=2)
    assert all(s in error for s in ("test_cap", "multiple spec IDs", "A", "B"))
    assert batch(tmp_path) == previous
    assert run(tmp_path, "coverage", "--design", path.name) == shared
    case.unlink()
    xml = tmp_path / "native.xml"
    xml.write_text(NATIVE.replace('<property name="spec_id" value="A"/>',
                                  '<property name="spec_id" value="A"/><property name="spec_id" value="B"/>'))
    error = run(tmp_path, *verify, "--junit", xml.name, "--revision", "build1", code=2)
    assert "multiple spec IDs" in error and "receipt" in error
    assert batch(tmp_path) == previous


@pytest.mark.spec("RUN-05")
def test_frozen_challenge_needs_an_attributable_business_failure(tmp_path):
    path = design(tmp_path, "VALID", "CAP", "OPEN-Q")
    before, after = (tmp_path / name for name in ("old.py", "fixed.py"))
    before.write_text("print(0)\n")
    after.write_text("import sys\nprint(min(int(sys.argv[1]), 100))\n")
    case = tmp_path / "test_refund.py"
    source = """import os, subprocess, sys, pytest
@pytest.mark.spec("VALID")
def test_valid():
    returned = subprocess.check_output([sys.executable, os.environ["QUALITYPROBE_TARGET"], "40"])
    assert int(returned) == 40
"""
    case.write_text(source)
    args = ["challenge", "VALID", path.name, case.name, before.name, after.name]
    artifacts = Path(".ai/qualityprobe/refunds")
    text = run(tmp_path, *args, "--artifacts", artifacts)
    assert text.startswith("DISTINGUISHED\tVALID\n")
    assert not (tmp_path / ".ai/qualityprobe/evidence.tsv").exists()
    for phase, status, code in (("before", "FAIL", 1), ("after", "PASS", 1)):
        directory = tmp_path / next(line.split("\t", 2)[-1] for line in text.splitlines()
                                    if line.startswith(phase + "\t"))
        assert directory.is_relative_to(tmp_path / artifacts / "challenges")
        replay = run(tmp_path, "coverage", directory / "specs.tsv", directory / "evidence.tsv",
                     "--design", path.name, code=code)
        assert f"{status}\tVALID" in replay and "MISSING\tCAP" in replay
        assert (directory / "witness-test.py").read_text() == source
    for replacement in ("assert int(returned) <= 100", 'pytest.skip("unavailable")',
                        'raise RuntimeError("unavailable")'):
        case.write_text(source.replace("assert int(returned) == 40", replacement))
        assert run(tmp_path, *args, code=1).startswith("NOT_DISTINGUISHED\tVALID")
    # A red case on one build and a different green case on the other are not a witness.
    case.write_text(source.replace("def test_valid():", """
@pytest.mark.parametrize("label", [subprocess.check_output(
    [sys.executable, os.environ["QUALITYPROBE_TARGET"], "40"], text=True).strip()])
def test_valid(label):"""))
    mismatch = run(tmp_path, *args, code=1)
    assert mismatch.startswith("NOT_DISTINGUISHED\tVALID") and "[0]" in mismatch and "[40]" in mismatch
    assert "identical" in run(tmp_path, *args[:-1], before.name, code=2)
    assert "pending" in run(tmp_path, "challenge", "OPEN-Q", *args[2:], code=2)


@pytest.mark.spec("RUN-06")
def test_challenge_checks_repairs_and_retained_contracts_in_one_batch(tmp_path):
    baseline = design(tmp_path, "VALID", "CAP", "ZERO", "UNTESTED", "OPEN-Q")
    before, after = tmp_path / "before.py", tmp_path / "after.py"
    before.write_text("import sys\nprint(0 if int(sys.argv[1]) == 40 else min(int(sys.argv[1]), 100))\n")
    case = tmp_path / "test_amounts.py"
    case.write_text("""import os, subprocess, sys, pytest
from pathlib import Path

target = Path(os.environ["QUALITYPROBE_TARGET"])

@pytest.fixture(scope="session", autouse=True)
def record_session():
    with target.with_suffix(".sessions").open("a") as log:
        log.write("run\\n")

def amount(requested):
    return int(subprocess.check_output([sys.executable, target, str(requested)]))

@pytest.mark.spec("VALID")
def test_valid():
    assert amount(40) == 40

@pytest.mark.spec("CAP")
def test_cap():
    assert amount(120) == 100

@pytest.mark.spec("ZERO")
def test_zero():
    assert amount(0) == 0
""")
    args = ("challenge", "VALID", baseline, case, before, after)
    preserve = ("--preserve", "CAP", "--artifacts", ".ai/qualityprobe/refunds", "--preserve", "ZERO")
    for implementation, result, cap in [
        ("int(sys.argv[1])", 1, "NOT_PRESERVED\tCAP\tbefore=Pass\tafter=Fail"),
        ("min(int(sys.argv[1]), 100)", 0, "PRESERVED\tCAP\tbefore=Pass\tafter=Pass"),
    ]:
        after.write_text(f"import sys\nprint({implementation})\n")
        output = run(tmp_path, *args, *preserve, code=result)
        assert output.startswith("DISTINGUISHED\tVALID\n")
        assert cap in output and "PRESERVED\tZERO\tbefore=Pass\tafter=Pass" in output
        for target in (before, after):
            sessions = target.with_suffix(".sessions")
            assert sessions.read_text().splitlines() == ["run"]
            sessions.unlink()
    missing = run(tmp_path, *args, "--preserve", "UNTESTED", code=1)
    assert "NOT_PRESERVED\tUNTESTED\tbefore=Missing\tafter=Missing" in missing
    assert "pending" in run(tmp_path, *args, "--preserve", "OPEN-Q", code=2)
    source = case.read_text()
    case.write_text(source.replace("def test_cap():",
                                   '@pytest.mark.parametrize("label", [amount(40)])\ndef test_cap(label):'))
    different = run(tmp_path, *args, "--preserve", "CAP", code=1)
    assert "NOT_PRESERVED\tCAP\tbefore=Pass\tafter=Pass" in different
    assert "test_cap[0]" in different and "test_cap[40]" in different
    case.write_text(source.replace("assert amount(120) == 100", "raise ValueError('bad setup')"))
    broken = run(tmp_path, *args, "--preserve", "CAP", code=1)
    assert "NOT_PRESERVED\tCAP\tbefore=Missing\tafter=Missing" in broken and "after\terror\t" in broken
    capabilities = json.loads(run(tmp_path, "capabilities", "--format", "json"))
    assert "challenge.preserve.v1" in capabilities["capabilities"]


@pytest.mark.spec("WORK-02")
def test_workspace_isolated_and_legacy_archive_still_readable(tmp_path):
    import hashlib
    import shutil

    path = design(tmp_path, "A")
    workspace = tmp_path / ".ai/qualityprobe"
    tests = workspace / "tests"
    tests.mkdir()
    (tests / "test_value.py").write_text("""import pytest
from hypothesis import given, strategies as st
@pytest.mark.spec("A")
@given(st.integers())
def test_value(n): assert n + 1 > n
""")
    report = run(tmp_path, "verify", "--design", path.name)
    assert "Binding: single" in report and "test_value" in report
    assert {p.name for p in tmp_path.iterdir()} == {path.name, ".ai"}
    assert list((tmp_path / ".ai").iterdir()) == [workspace]
    assert run(tmp_path, "coverage", "--design", path.name) == report

    # Recreate a pre-binding archive using the public v0.6 inventory format.
    old = tmp_path / "old"
    legacy = old / ".ai"
    shutil.copytree(workspace, legacy)
    shutil.copy(path, old)
    pointer = legacy / "evidence.tsv"
    _, row = pointer.read_text().splitlines()
    relative, _ = row.split("\t")
    archived = legacy / relative
    (archived / "binding.txt").unlink()
    inventory = archived / "sources.tsv"
    lines = [line for line in inventory.read_bytes().splitlines(keepends=True)
             if not line.startswith(b"binding.txt\t")]
    inventory.write_bytes(b"".join(lines))
    seal = hashlib.sha256(inventory.read_bytes()).hexdigest()
    pointer.write_text(f"run\tsources_sha256\n{relative}\t{seal}\n")
    legacy_report = run(old, "coverage", "--design", path.name)
    assert legacy_report == report.replace("Binding: single\n", "")
    assert not (legacy / "qualityprobe").exists()


@pytest.mark.spec("SPEC-04")
def test_wiki_headings_preserve_the_named_section(tmp_path):
    source = design(tmp_path, "A")
    text = source.read_text().replace("## Behaviour", "## Behaviour\n\n###\n\n### &nbsp;")
    source.write_bytes(text.replace("\n", "\r\n").encode())
    (tmp_path / "notes.spec.md").write_text("# Notes\n\n###\n\n![图](img/flow.png)\n", encoding="utf-8")
    proc = subprocess.run([os.environ["QUALITYPROBE_CLI"], "specs", "export", "."],
                          cwd=tmp_path, text=True, encoding="utf-8", capture_output=True)
    assert proc.returncode == 0
    assert proc.stdout.splitlines()[1:] == ["A\tdesign.spec.md\tProduct / Behaviour\tproduct\tAccept A"]
    assert all(part in proc.stderr for part in
               ("notes.spec.md:3:", "design.spec.md:5:", "design.spec.md:7:", "warning", "###"))
    assert "no declared requirement tables" in run(tmp_path, "specs", "export", "notes.spec.md", code=2)
    source.write_text(text.replace("## Behaviour", "## Bad\tTitle"))
    error = run(tmp_path, "specs", "export", ".", code=2)
    assert "design.spec.md" in error and "line 3" in error and "Bad\\tTitle" in error


@pytest.mark.spec("WORK-03")
def test_independent_artifacts_in_one_project(tmp_path):
    legacy = tmp_path / "tests/qualityprobe"
    legacy.mkdir(parents=True)
    (legacy / "test_wrong.py").write_text("raise RuntimeError('wrong FE')\n")
    first, second = (Path(".ai/qualityprobe") / name for name in ("pause", "lifecycle"))
    reports = []
    for root, spec in ((first, "A"), (second, "B")):
        (tmp_path / root).mkdir(parents=True)
        source = root / "feature.spec.md"
        (tmp_path / source).write_text(
            "# Feature\n\n<!-- qualityprobe:requirements -->\n\n"
            f"| ID | Module | Description |\n|---|---|---|\n| {spec} | api | Accept {spec} |\n")
        run(tmp_path, "specs", "export", source, "--output", root / "specs.tsv")
        if root == first:
            tests = tmp_path / root / "tests"
            tests.mkdir()
            (tests / "test_accept.py").write_text(
                "import pytest\n@pytest.mark.spec('A')\ndef test_accept(): assert 1 + 1 == 2\n")
        xml = tmp_path / "report.xml"
        xml.write_text(NATIVE.replace('value="A"', f'value="{spec}"'))
        report = run(tmp_path, "verify", "--artifacts", root, "--design", source,
                     "--junit", xml.name, "--revision", "build1")
        assert f"PASS\t{spec}" in report and str(tmp_path / root / "specs.tsv") in report
        assert str(tmp_path / root / "evidence.tsv") in report
        if root == first:
            assert "test_accept" in report and (tmp_path / root / "cache/pytest").is_dir()
        reports.append(report)
    for root, report in zip((first, second), reports):
        assert run(tmp_path, "coverage", "--artifacts", root, "--design", root / "feature.spec.md") == report
    assert not (tmp_path / ".ai/qualityprobe/evidence.tsv").exists()
    err = run(tmp_path, "verify", "--artifacts", first, "--design", second / "feature.spec.md", code=2)
    assert all(part in err for part in (str(tmp_path / first / "specs.tsv"),
                                        str(tmp_path / first / "evidence.tsv"), "B: missing"))
    assert run(tmp_path, "coverage", "--artifacts", first, "--design", first / "feature.spec.md") == reports[0]


@pytest.mark.spec("RUN-04")
@pytest.mark.parametrize(("outcome", "verdict", "code"), [("", "PASS", 0), ("<failure/>", "FAIL", 1)])
def test_native_shared_result_keeps_one_testcase(tmp_path, outcome, verdict, code):
    ids = ["STATUS", "TIMEOUT", "NETWORK"]
    path = design(tmp_path, *ids)
    name = "TestE2bGetSandbox/成功获取sandbox返回200"
    xml = tmp_path / "native.xml"
    xml.write_text(
        NATIVE.replace("receipt", name)
        .replace('<property name="spec_id" value="A"/>',
                 "".join(f'<property name="spec_id" value="{i}"/>' for i in ids))
        .replace("</testcase>", outcome + "</testcase>"), encoding="utf-8")
    args = ["verify", "--design", path.name, "--junit", xml.name, "--revision", "build1"]
    error = run(tmp_path, *args, code=2)
    assert "--binding shared" in error and "references/native-junit.md" in error
    report = run(tmp_path, *args, "--binding", "shared", code=code)
    assert report.startswith(f"Coverage: {3 if code == 0 else 0}/3\nReach: 3/3\n")
    for spec in ids:
        entry = report.split(f"{verdict}\t{spec}\t")[1].splitlines()
        assert entry[2].endswith("native-0.xml " + name)
    assert run(tmp_path, "coverage", "--design", path.name, code=code) == report


@pytest.mark.spec("SPEC-07")
def test_installed_source_trace_checks_source_location_and_disposition(tmp_path):
    guide = skill_reference("source-review.md").read_text(encoding="utf-8")
    source = guide.split("```markdown\n", 1)[1].split("\n```", 1)[0]
    trace = guide.split("```tsv\n", 1)[1].split("\n```", 1)[0]
    source_dir = tmp_path / "docs"
    source_dir.mkdir()
    (source_dir / "pause.md").write_bytes(source.replace("\n", "\r\n").encode("utf-8"))
    baseline = design(tmp_path, "PAUSE-07", "PAUSE-08", "PAUSE-09-Q")
    mapping = tmp_path / "source-trace.tsv"
    check = ("specs", "trace", baseline, ".", mapping)
    mapping.write_text(trace.replace("L3\t", "L2-L3\t"), encoding="utf-8")
    assert "4 rows, 3 specifications" in run(tmp_path, *check, isolated=True)
    for invalid, message in [
        (trace.replace("L3", "L4"), "quoted text not found"),
        (trace.replace("L5", "L0"), "invalid anchor"),
        (trace.replace("L5", "L5-L999"), "outside the source"),
        (trace.replace("confirmed\tPAUSE-07", "pending\tPAUSE-07"), "disagrees"),
        (trace.replace("PAUSE-09-Q", "UNKNOWN"), "unknown specification"),
        (trace.replace("docs/pause.md", "../outside"), "relative source path"),
        ("\n".join(line for line in trace.splitlines() if "PAUSE-08" not in line),
         "missing source reference for PAUSE-08"),
    ]:
        mapping.write_text(invalid, encoding="utf-8")
        assert message in run(tmp_path, *check, code=2, isolated=True)
