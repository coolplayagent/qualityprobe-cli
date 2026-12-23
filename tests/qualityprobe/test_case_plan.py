"""Check the planned acceptance scope through the packaged CLI and archived reports."""
import tempfile
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest
from hypothesis import example, given, settings, strategies as st

from test_acceptance import batch, design, invoke, run, skill_reference


HEADER = "spec_id\trunner\tclassname\tname\n"
AMOUNT = "A\tjunit\trefund\tamount"
CAP = "A\tjunit\trefund\tcap"


def write_plan(root, *rows, eol="\n"):
    plan = root / "case-plan.tsv"
    plan.write_bytes((HEADER + "".join(row + "\n" for row in rows)).replace("\n", eol).encode())
    return plan


def report(root, filename, *cases):
    suite = ET.Element("testsuite", tests=str(len(cases)))
    props = ET.SubElement(suite, "properties")
    for k, v in [("qualityprobe.revision", "build"), ("qualityprobe.collected", str(len(cases)))]:
        ET.SubElement(props, "property", name=k, value=v)
    for ids, classname, name, outcome in cases:
        case = ET.SubElement(suite, "testcase", name=name, classname=classname)
        props = ET.SubElement(case, "properties")
        for spec_id in ids:
            ET.SubElement(props, "property", name="spec_id", value=spec_id)
        if outcome:
            ET.SubElement(case, outcome)
    path = root / filename
    ET.ElementTree(suite).write(path, encoding="utf-8")
    return path


@pytest.mark.spec("WORK-04")
def test_each_verifier_identifies_its_own_batch(tmp_path):
    source = design(tmp_path, "A")
    files = [report(tmp_path, f"{i}.xml", (["A"], "C", f"check{i}", "failure" if i % 2 else None))
             for i in range(4)]
    args = ["verify", "--design", source, "--revision", "build"]
    for subdir in (None, "demo FE"):
        work = tmp_path / ".ai/qualityprobe"
        flags = []
        if subdir:
            work /= subdir
            flags = ["--artifacts", work]
            run(tmp_path, "specs", "export", source, "--output", work / "specs.tsv")

        # Do not read the latest pointer until after all processes have finished.
        with ThreadPoolExecutor(max_workers=4) as pool:
            jobs = [pool.submit(invoke, tmp_path, *args, *flags, "--junit", xml, code=i % 2)
                    for i, xml in enumerate(files)]
        seen = set()
        for i, job in enumerate(jobs):
            live = job.result()
            lines = [s for s in live.stderr.splitlines() if s.startswith("Run evidence: ")]
            assert len(lines) == 1, live.stderr
            relative = Path(lines[0].split(": ", 1)[1])
            assert len(relative.parts) == 3 and relative.parts[0] == "runs"
            assert relative.parts[1].startswith("run-") and relative.name == "evidence.tsv"
            assert relative not in seen and "Run evidence:" not in live.stdout
            seen.add(relative)
            actual = run(tmp_path, "coverage", "--design", source, "--evidence", work / relative,
                         code=i % 2, isolated=True)
            assert f"C::check{i}" in actual
            assert actual == live.stdout.split("Specs: ", 1)[0]
        pointer = work / "evidence.tsv"
        last = pointer.read_bytes()
        broken = tmp_path / "test_collection_error.py"
        broken.write_text("raise RuntimeError('collection failed')\n", encoding="utf-8")
        for invalid in (["--junit", "missing.xml"], ["--tests", broken]):
            failure = invoke(tmp_path, *args, *flags, *invalid, code=2)
            assert "Run evidence:" not in failure.stderr and pointer.read_bytes() == last


def verify(root, source, *files, plan=None, code=0, extra=()):
    args = ["verify", "--design", source, "--revision", "build", *extra]
    for filename in files:
        args.extend(("--junit", filename))
    if plan is not None:
        args.extend(("--case-plan", plan))
    live = run(root, *args, code=code)
    assert run(root, "coverage", "--design", source, code=code, isolated=True) == live
    return live


@pytest.mark.spec("COV-01")
@pytest.mark.probe_example("mixed verdicts", records=[
    ("A", ""), ("A", "failure"), ("B", ""), ("B", "skipped"), ("C", "error")])
@settings(max_examples=16, derandomize=True, deadline=None)
@example(records=[])
@example(records=[("A", ""), ("B", ""), ("C", "")])
@given(records=st.lists(st.tuples(st.sampled_from("ABC"),
                                  st.sampled_from(["", "failure", "error", "skipped"])), max_size=12))
def test_duplicate_and_reordered_shards_match_the_outcome_sets(records):
    # Independently derive each verdict from sets of observed outcomes. Missing
    # IDs, a failed case alongside a pass and an interrupted run differ.
    outcomes = {key: {result for spec, result in records if key == spec} for key in "ABC"}
    expected = {key: "FAIL" if "failure" in seen else "PASS" if seen == {""} else "MISSING"
                for key, seen in outcomes.items()}
    covered = list(expected.values()).count("PASS")
    reached = sum(bool(seen & {"", "failure"}) for seen in outcomes.values())
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        source = design(root, *"ABC")
        cases = [(spec, "ledger", f"check-{i}", result) for i, (spec, result) in enumerate(records)]
        original = report(root, "original.xml", *cases)
        shuffled = report(root, "shuffled.xml", *reversed(cases))
        code = int(covered < 3)
        one = verify(root, source, original, code=code)
        assert verify(root, source, shuffled, code=code) == one
        repeated = verify(root, source, shuffled, original, code=code)
        for output in (one, repeated):
            assert output.startswith(f"Coverage: {covered}/3\nReach: {reached}/3\n")
            actual = [line.split("\t")[:2] for line in output.splitlines()
                      if line.startswith(("PASS\t", "FAIL\t", "MISSING\t"))]
            assert actual == [[expected[spec], spec] for spec in "ABC"]


@pytest.mark.spec("PLAN-01")
def test_export_retains_missing_and_incomplete_cases_and_rejects_bad_archives(tmp_path):
    source = design(tmp_path, "A")
    empty = report(tmp_path, "empty.xml", ("", "", "unbound", ""))
    verify(tmp_path, source, empty, code=1)
    snapshot = tmp_path / "proposed.tsv"
    snapshot.write_text("keep", encoding="utf-8")
    args = ["cases", "export", ".ai/qualityprobe/evidence.tsv"]
    assert "no" in run(tmp_path, *args, "--output", snapshot, code=2).lower()
    assert snapshot.read_text() == "keep"
    xml = report(tmp_path, "input.xml", ("A", "refund", "amount", "failure"),
                 ("A", "", "skip", "skipped"), ("A", "ledger", "attempt", "error"),
                 ("", "", "unbound", ""))
    verify(tmp_path, source, xml, plan=write_plan(tmp_path, CAP), code=1)
    expected = HEADER + "".join(row + "\n" for row in sorted([
        AMOUNT, CAP, "A\tjunit\t\tskip", "A\tjunit\tledger\tattempt"]))
    assert run(tmp_path, *args, isolated=True) == expected
    run(tmp_path, *args, "--output", snapshot, isolated=True)
    assert snapshot.read_bytes() == expected.encode()
    assert "overwrite" in run(tmp_path, *args, "--output", tmp_path / args[-1], code=2)
    assert run(tmp_path, *args) == expected
    (batch(tmp_path) / "native-0.xml").write_bytes(b"changed")
    assert "checksum" in run(tmp_path, *args, "--output", snapshot, code=2)
    assert snapshot.read_bytes() == expected.encode()


@pytest.mark.spec("PLAN-02")
def test_required_cases_are_not_replaced_by_extra_passes(tmp_path):
    source = design(tmp_path, "A", "B", "C", "D-Q")
    prior = report(tmp_path, "prior.xml", ("A", "refund", "amount", ""),
                   ("A", "refund", "cap", ""), ("B", "", "reject", ""), ("C", "", "reset", ""))
    verify(tmp_path, source, prior)
    frozen = tmp_path / "frozen.tsv"
    run(tmp_path, "cases", "export", batch(tmp_path) / "evidence.tsv", "--output", frozen)
    # Same number of cases, different names. A has a pass, B has a failure and C is absent.
    current = report(tmp_path, "current.xml", ("A", "refund", "amount", ""),
                     ("A", "refund", "extra", ""), ("B", "", "crash", "failure"),
                     ("A", "", "extra", ""))
    live = verify(tmp_path, source, current, plan=frozen, code=1)
    assert live.startswith("Coverage: 0/3\nReach: 2/3\n")
    assert "Required bindings present: 1/4" in live
    assert "MISSING\tA\t" in live and "FAIL\tB\t" in live and "MISSING\tC\t" in live
    assert "PENDING\tD-Q" in live
    missing = [line for line in live.splitlines() if line.startswith("  absent\t")]
    assert len(missing) == 3 and all(any(name in row for row in missing) for name in ("cap", "reset", "reject"))


@pytest.mark.spec("PLAN-03")
def test_invalid_plan_never_starts_consumer_or_replaces_index(tmp_path):
    source = design(tmp_path, "A", "P-Q")
    xml = report(tmp_path, "data.xml", ("A", "refund", "amount", ""))
    verify(tmp_path, source, xml)
    previous = batch(tmp_path)
    assert "--revision" in run(tmp_path, "verify", "--design", source, "--revision",
                               "--problems-only", code=2)
    test = tmp_path / "test_side_effect.py"
    test.write_text('from pathlib import Path\nPath("asked").touch()\n', encoding="utf-8")
    plan = write_plan(tmp_path, AMOUNT)
    plan.write_text("spec_id\tname\nA\tamount\n", encoding="utf-8")
    assert "header" in run(tmp_path, "verify", "--design", source, "--tests", test,
                           "--case-plan", plan, code=2)
    assert previous == batch(tmp_path) and not (tmp_path / "asked").exists()
    for rows in [[], [AMOUNT, AMOUNT], ["P-Q\tjunit\t\topen"], ["Z\tjunit\t\tunknown"],
                 ["A\tpytest\twrong-class\tcase"], ["A\tjunit\t\t  "], ["A\tother\t\tname"],
                 ["A\tjunit\t\tcontrol\rname"], ["A\tjunit\ttoo\tmany\tfields"]]:
        plan = write_plan(tmp_path, *rows)
        error = run(tmp_path, "verify", "--design", source, "--tests", test, "--case-plan", plan, code=2)
        assert "case-plan.tsv" in error and not (tmp_path / "asked").exists()
        assert previous == batch(tmp_path)


@pytest.mark.spec("PLAN-04")
def test_receipt_counts_are_distinct_from_business_outcomes(tmp_path):
    source = design(tmp_path, "A")
    plan = write_plan(tmp_path, AMOUNT, CAP)
    incomplete = report(tmp_path, "incomplete.xml", ("A", "refund", "amount", "skipped"),
                        ("A", "refund", "cap", "error"))
    result = verify(tmp_path, source, incomplete, plan=plan, code=1)
    assert "Required bindings present: 2/2" in result
    assert result.startswith("Coverage: 0/1\nReach: 0/1\n") and "absent" not in result
    first = report(tmp_path, "one.xml", ("A", "refund", "amount", ""))
    second = report(tmp_path, "two.xml", ("A", "refund", "amount", "failure"))
    result = verify(tmp_path, source, first, second, plan=plan, code=1)
    assert "Required bindings present: 1/2" in result and "FAIL\tA\t" in result
    assert "pass\tnative-0.xml" in result and "fail\tnative-1.xml" in result
    assert run(tmp_path, "cases", "export", batch(tmp_path) / "evidence.tsv") == HEADER + AMOUNT + "\n" + CAP + "\n"


@pytest.mark.spec("PLAN-05")
def test_match_raw_tuples_across_shards_and_binding_modes(tmp_path):
    source = design(tmp_path, "A", "B")
    required = ["A\tjunit\ta::b\tc", "A\tjunit\ta\tb::c", "B\tjunit\ta\tb::c", "B\tjunit\t\t 准备 "]
    plan = write_plan(tmp_path, *required)
    first = report(tmp_path, "one.xml", ("A", "a::b", "c", ""), ("B", "", " 准备 ", ""))
    second = report(tmp_path, "two.xml", ("AB", "a", "b::c", ""))
    for files in [(first, second), (second, first)]:
        live = verify(tmp_path, source, *files, plan=plan, extra=("--binding", "shared"))
        assert "Required bindings present: 4/4" in live and "Coverage: 2/2" in live
        exported = run(tmp_path, "cases", "export", batch(tmp_path) / "evidence.tsv")
        assert sorted(exported.splitlines()[1:]) == sorted(required)
    changed = report(tmp_path, "changed.xml", ("B", "a::b", "c", ""), ("B", "", "准备", ""))
    live = verify(tmp_path, source, changed, second, plan=plan, extra=("--binding", "shared"), code=1)
    assert "Required bindings present: 2/4" in live
    assert "MISSING\tA" in live and "MISSING\tB" in live


@pytest.mark.spec("PLAN-05")
def test_pytest_parameter_disappears_despite_an_unrelated_junit_pass(tmp_path):
    source = design(tmp_path, "REFUND-02")
    work = tmp_path / ".ai/qualityprobe"
    sample = skill_reference("case-plan.md").read_text(encoding="utf-8")
    plan = work / "case-plan.tsv"
    plan.write_text(sample.split("```tsv\n", 1)[1].split("```", 1)[0], encoding="utf-8")
    test = work / "tests/test_refund.py"
    test.parent.mkdir()
    test.write_text("""
import pytest

@pytest.mark.spec("REFUND-02")
@pytest.mark.parametrize("amount", [pytest.param(40, id="regular"), pytest.param(120, id="over")])
def test_amount(amount):
    assert min(amount, 100) <= 100
""", encoding="utf-8")
    ledger = (("REFUND-02",), "ledger.RefundTest", "accepts_partial", "")
    first = report(tmp_path, "first.xml", ledger)
    live = verify(tmp_path, source, first, plan=plan)
    assert "Required bindings present: 2/2" in live
    proposed = work / "proposed.tsv"
    run(tmp_path, "cases", "export", batch(tmp_path) / "evidence.tsv", "--output", proposed)
    node = ".ai/qualityprobe/tests/test_refund.py::test_amount[over]"
    assert f"REFUND-02\tpytest\t\t{node}" in proposed.read_text(encoding="utf-8").splitlines()
    test.write_text(test.read_text(encoding="utf-8").replace(', pytest.param(120, id="over")', ''),
                    encoding="utf-8")
    other = report(tmp_path, "other.xml", ledger, (("REFUND-02",), "", node, ""))
    live = verify(tmp_path, source, other, plan=proposed, code=1)
    assert "MISSING\tREFUND-02\t" in live and "Required bindings present: 2/3" in live
    assert f"  absent\tpytest\t\t{node}" in live


@pytest.mark.spec("AUD-04")
def test_replay_uses_sealed_plan_without_external_files(tmp_path):
    source = design(tmp_path, "A")
    xml = report(tmp_path, "one.xml", ("A", "refund", "amount", ""))
    plan = write_plan(tmp_path, CAP, AMOUNT)
    live = verify(tmp_path, source, xml, plan=plan, code=1)
    plan.unlink()
    xml.unlink()
    assert run(tmp_path, "coverage", "--design", source, code=1, isolated=True) == live
    args = ["inspect", source, source, "--revision", "build"]
    assert run(tmp_path, *args, code=1, isolated=True).endswith(live)
    (batch(tmp_path) / "case-plan.tsv").write_bytes((HEADER + AMOUNT + "\n").encode())
    for command in (args, ["coverage", "--design", source]):
        error = run(tmp_path, *command, code=2)
        assert "case-plan.tsv" in error and "checksum" in error


@pytest.mark.spec("AUD-05")
def test_inspect_requires_the_independently_frozen_set(tmp_path):
    source = design(tmp_path, "A")
    xml = report(tmp_path, "one.xml", ("A", "refund", "amount", ""), ("A", "refund", "cap", ""))
    args = ["inspect", source, source, "--revision", "build"]
    for partial in (False, True):
        requested = write_plan(tmp_path, AMOUNT) if partial else None
        verify(tmp_path, source, xml, plan=requested)
        assert "Coverage: 1/1" in run(tmp_path, *args)
        plan = write_plan(tmp_path, AMOUNT, CAP)
        mismatch = run(tmp_path, *args, "--case-plan", plan, code=1)
        assert "CASE_PLAN_MISMATCH" in mismatch and "MISSING\tA" in mismatch
        assert "Coverage:" not in mismatch and "Reach:" not in mismatch
    verify(tmp_path, source, xml, plan=write_plan(tmp_path, AMOUNT, CAP))
    plan = write_plan(tmp_path, CAP, AMOUNT, eol="\r\n")
    matched = run(tmp_path, *args, "--case-plan", plan, isolated=True)
    assert "Required bindings present: 2/2" in matched and "Coverage: 1/1" in matched


@pytest.mark.spec("WORK-01")
@settings(max_examples=12, derandomize=True, deadline=None)
@example(["stale", "pass", "invalid", "failure", "pass", "omitted", "error"])
@given(st.lists(st.sampled_from(["pass", "failure", "error", "skipped", "omitted", "stale", "invalid"]),
                min_size=1, max_size=7))
def test_retries_keep_every_published_verdict(actions):
    # This model only stores an immutable run index after a completed call.
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        source = design(root, "A")
        index = root / ".ai/qualityprobe/evidence.tsv"
        history = {}
        for event in actions:
            previous = index.read_bytes() if index.exists() else None
            plan = write_plan(root, AMOUNT, AMOUNT if event == "invalid" else CAP)
            cases = [("A", "refund", "amount", "")]
            if event != "omitted":
                outcome = event if event in ("failure", "skipped", "error") else ""
                cases.append(("A", "refund", "cap", outcome))
            xml = report(root, "input.xml", *cases)
            revision = "stale" if event == "stale" else "build"
            invalid = event in ("invalid", "stale")
            code = 2 if invalid else int(event != "pass")
            live = run(root, "verify", "--design", source, "--junit", xml,
                       "--case-plan", plan, "--revision", revision, code=code)
            if invalid:
                assert (index.read_bytes() if index.exists() else None) == previous
                continue
            status = {"pass": "PASS", "failure": "FAIL"}.get(event, "MISSING")
            assert f"{status}\tA\t" in live and "Reach: 1/1" in live
            assert f"Required bindings present: {1 if event == 'omitted' else 2}/2" in live
            sealed = batch(root) / "evidence.tsv"
            assert sealed not in history
            history[sealed] = (code, live)
        for sealed, (code, live) in history.items():
            assert run(root, "coverage", "--design", source, "--evidence", sealed,
                       code=code, isolated=True) == live
