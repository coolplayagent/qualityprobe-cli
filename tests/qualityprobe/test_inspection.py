"""Use the public CLI to inspect evidence from an independent consumer project."""
import xml.etree.ElementTree as ET

import pytest

from test_acceptance import batch, invoke, run


def baseline(root, version, rows):
    path = root / version / "contract.spec.md"
    path.parent.mkdir(exist_ok=True)
    path.write_text("# Product\n\n<!-- qualityprobe:requirements -->\n\n"
                    "| ID | Module | Description |\n|---|---|---|\n" +
                    "".join(f"| {key} | demo | {value} |\n" for key, value in rows),
                    encoding="utf-8")
    return path


def archive(root, design, revision, cases, code=0):
    run(root, "specs", "export", design, "--output", ".ai/qualityprobe/specs.tsv")
    suite = ET.Element("testsuite", tests=str(len(cases)))
    props = ET.SubElement(suite, "properties")
    for key, value in [("qualityprobe.revision", revision), ("qualityprobe.collected", str(len(cases)))]:
        ET.SubElement(props, "property", name=key, value=value)
    for case_id in cases:
        case = ET.SubElement(suite, "testcase", name=f"check_{case_id}")
        ET.SubElement(ET.SubElement(case, "properties"), "property", name="spec_id", value=case_id)
    xml = root / "tests.xml"
    ET.ElementTree(suite).write(xml, encoding="utf-8")
    run(root, "verify", "--design", design, "--junit", xml, "--revision", revision, code=code)
    return batch(root)


@pytest.mark.spec("AUD-02")
def test_inspection_needs_evidence_for_the_target_revision_and_baseline(tmp_path):
    old = baseline(tmp_path, "v1", [("A", "Refund $20")])
    current = baseline(tmp_path, "v2", [("A", "Refund $40")])
    old_run = archive(tmp_path, old, "build-1", ["A"])
    args = ["inspect", old, current, "--revision", "build-2"]
    stale = run(tmp_path, *args, code=1)
    assert "REVISION_MISMATCH" in stale and "BASELINE_MISMATCH" in stale
    assert "MISSING\tA\tRefund $40" in stale and "PASS\tA" not in stale
    # Inspect a historical batch directly, even when the latest pointer changes.
    archive(tmp_path, current, "build-2", ["A"])
    prior = run(tmp_path, "inspect", old, old, "--revision", "build-1",
                "--evidence", old_run / "evidence.tsv")
    assert "PASS\tA\tRefund $20" in prior and "Coverage: 1/1" in prior
    wrong_build = run(tmp_path, "inspect", current, current, "--revision", "build-3", code=1)
    assert "REVISION_MISMATCH" in wrong_build and "BASELINE_MISMATCH" not in wrong_build
    absent = run(tmp_path, *args, "--evidence", tmp_path / "不存在" / "evidence.tsv", code=1)
    assert "NO_EVIDENCE" in absent and "不存在" in absent and "MISSING\tA" in absent
    (old_run / "revision.txt").write_text("build-2", encoding="utf-8")
    assert "checksum mismatch" in run(tmp_path, *args, "--evidence", old_run / "evidence.tsv", code=2)


@pytest.mark.spec("AUD-03")
def test_inspection_explains_weakened_baselines_and_missing_reruns(tmp_path):
    old = baseline(tmp_path, "v1", [("A", "refund $20"), ("B", "allow retry"), ("C", "audit"), ("D", "notify")])
    current = baseline(tmp_path, "v2", [("A", "refund $40"), ("B-Q", "allow retry?"), ("E", "refund once"),
                                       ("D", "【待定：通知渠道】")])
    args = ["inspect", old, current, "--revision", "build-2"]
    absent = run(tmp_path, *args, code=1)
    assert "NO_EVIDENCE" in absent and "MISSING\tE" in absent
    archive(tmp_path, current, "build-2", ["A"], code=1)
    report = run(tmp_path, *args, code=1)
    assert all(label in report for label in ["Confirmed specifications: 4 -> 2", "ADDED\tE", "REMOVED\tC",
               "TO_PENDING\tB-Q", "TO_PENDING\tD", "EXPECTATION_CHANGED\tA",
               "refund $20", "refund $40", "PENDING\tB-Q", "MISSING\tE", "PASS\tA"])
    assert report.count("decision_ref\tNEEDS_REVIEW") == 4
    archive(tmp_path, current, "build-2", ["A", "E"])
    complete = run(tmp_path, *args)
    assert "Coverage: 2/2" in complete and "decision_ref\tNEEDS_REVIEW" in complete
    decisions = tmp_path / "decisions.tsv"
    decisions.write_text("spec_id\tdecision_ref\nA\tRFC-7 §2\nB-Q\tFE-22\nC\tFE-23\nD\tFE-24\n",
                         encoding="utf-8")
    checked = run(tmp_path, *args, "--decisions", decisions)
    assert "decision_ref\tRFC-7 §2" in checked and "NEEDS_REVIEW" not in checked and "Coverage: 2/2" in checked


@pytest.mark.spec("AUD-03")
def test_exact_ids_take_precedence_over_candidate_suffix_pairing(tmp_path):
    old = baseline(tmp_path, "v1", [("A", "mandatory"), ("A-Q", "optional?"), ("B-Q-Q", "separate?"),
                                   ("B", "one retry")])
    current = baseline(tmp_path, "v2", [("A-Q", "optional?"), ("B-Q", "one retry?")])
    result = run(tmp_path, "inspect", old, current, "--revision", "build-2", code=1)
    assert "REMOVED\tA\n" in result and "TO_PENDING\tA-Q" not in result
    assert "REMOVED\tB-Q-Q" in result and result.count("TO_PENDING\tB-Q") == 1


@pytest.mark.spec("AUD-06")
def test_required_decisions_are_separate_from_current_coverage(tmp_path):
    old = baseline(tmp_path, "v1", [("A", "old"), ("B", "cap"), ("C", "retain"), ("D-Q", "open?")])
    current = baseline(tmp_path, "v2", [("A", "new"), ("B-Q", "cap?"), ("D", "closed"), ("E", "extra")])
    archive(tmp_path, current, "build", ["A", "D", "E"])
    args = ["inspect", old, current, "--revision", "build"]
    assert run(tmp_path, *args).count("NEEDS_REVIEW") == 3
    assert "--revision" in run(tmp_path, *args[:-1], "--require-decisions", code=2)
    strict = [*args, "--require-decisions"]
    no_references = run(tmp_path, *strict, code=1)
    assert "Coverage: 3/3\nReach: 3/3" in no_references
    assert "Required decision references: 0/3" in no_references
    decisions = tmp_path / "refs.tsv"
    refs = "spec_id\tdecision_ref\nA\tRFC-2\nB-Q\tFE-7\nC\t"
    decisions.write_text(refs + "NEEDS_REVIEW\n", encoding="utf-8")
    strict += ["--decisions", decisions, "--problems-only"]
    partial = run(tmp_path, *strict, code=1)
    assert "Required decision references: 2/3" in partial and "REMOVED\tC" in partial
    assert "EXPECTATION_CHANGED\tA" in partial and "PASS\tA" not in partial
    decisions.write_text(refs + "FE-8\n", encoding="utf-8")
    complete = run(tmp_path, *strict)
    assert "Required decision references: 3/3" in complete and "NEEDS_REVIEW" not in complete
    unchanged = run(tmp_path, "inspect", current, current, "--require-decisions", "--revision", "build")
    assert "Required decision references: 0/0" in unchanged
    assert "inspect" in run(tmp_path, *strict, "--require-decisions", code=2)


@pytest.mark.spec("COV-04")
def test_problem_view_is_a_lossless_filter_of_the_full_report(tmp_path):
    from test_case_plan import report, write_plan

    source = baseline(tmp_path, "v1", [("A", "green"), ("B", "failure"), ("C", "absent"), ("D-Q", "open?")])
    run(tmp_path, "specs", "export", source, "--output", ".ai/qualityprobe/specs.tsv")
    xml = report(tmp_path, "cases.xml", ("A", "", "pass_one", ""), ("B", "", "fail_two", "failure"))
    plan = write_plan(tmp_path, "A\tjunit\t\tpass_one", "C\tjunit\t\tmissing")
    live = run(tmp_path, "verify", "--problems-only", "--design", source, "--junit", xml,
               "--case-plan", plan, "--revision", "build", code=1)
    assert live.startswith("Coverage: 1/3\nReach: 2/3")
    assert all(text in live for text in ["FAIL\tB", "fail_two", "MISSING\tC", "absent\tjunit",
                                         "PENDING\tD-Q", "Required bindings present: 1/2"])
    assert "PASS\tA" not in live and "pass_one" not in live
    assert run(tmp_path, "coverage", "--design", source, "--problems-only", code=1) == live
    full = run(tmp_path, "coverage", "--design", source, code=1)
    assert "PASS\tA" in full and "pass_one" in full
    assert full[:full.index("PASS\tA")] + full[full.index("FAIL\tB"):] == live
    inspected = run(tmp_path, "inspect", source, source, "--revision", "build",
                    "--problems-only", "--case-plan", plan, code=1)
    assert inspected.endswith(live)


@pytest.mark.spec("AUD-07")
def test_inspection_counts_only_applicable_decision_references(tmp_path):
    old = baseline(tmp_path, "before", [("A", "keep"), ("B", "withdraw"), ("C", "audit"),
                                        ("D-Q", "open?"), ("E-Q", "old question?")])
    new = baseline(tmp_path, "after", [("A", "keep"), ("C-Q", "audit?"), ("D", "closed"),
                                        ("E-Q", "reworded?"), ("F", "added")])
    new.write_text(new.read_text(encoding="utf-8").replace("| A | demo |", "| A | moved |"),
                   encoding="utf-8")
    archive(tmp_path, new, "r2", ["A", "D", "F"])
    refs = tmp_path / "decisions.tsv"
    # An old ID for the transition and a reference on an addition cannot cover C-Q.
    decisions = "spec_id\tdecision_ref\nB\tRFC-9\nC\tRFC-3\nF\tRFC-4\n"
    refs.write_text(decisions, encoding="utf-8")
    args = ["inspect", old, new, "--revision", "r2", "--require-decisions", "--decisions", refs]
    partial = run(tmp_path, *args, code=1)
    assert "Required decision references: 1/2" in partial
    assert "REMOVED\tB" in partial and "TO_PENDING\tC-Q" in partial
    assert partial.count("NEEDS_REVIEW") == 1
    refs.write_text(decisions + "C-Q\tRFC-5\n", encoding="utf-8")
    complete = run(tmp_path, *args)
    assert "Required decision references: 2/2" in complete and "decision_ref\tRFC-5" in complete
    assert "NEEDS_REVIEW" not in complete
    unchanged = run(tmp_path, "inspect", new, new, "--revision", "r2", "--require-decisions")
    assert "Required decision references: 0/0" in unchanged


@pytest.mark.spec("AUD-08")
def test_replay_only_the_selected_evidence_index(tmp_path):
    old = baseline(tmp_path, "before", [("A", "cap"), ("B", "keep"), ("C-Q", "who retries?")])
    new = baseline(tmp_path, "after", [("A", "new cap")])
    old_run = archive(tmp_path, old, "build1", ["A"], code=1)
    old_live = run(tmp_path, "coverage", "--design", old, code=1)
    latest = archive(tmp_path, new, "build2", ["A"])
    new_live = run(tmp_path, "coverage", "--design", new)
    evidence = tmp_path / ".ai/qualityprobe/evidence.tsv"
    # No neighboring project snapshot, no default tests or CLI configuration.
    (evidence.parent / "specs.tsv").unlink()
    selected = ["coverage", "--design", old, "--evidence", old_run / "evidence.tsv"]
    assert run(tmp_path, *selected, isolated=True, code=1) == old_live
    problems = run(tmp_path, *selected, "--problems-only", code=1, isolated=True)
    assert "PASS\tA" not in problems and "MISSING\tB" in problems and "PENDING\tC-Q" in problems
    for index in (evidence, latest / "evidence.tsv"):
        replay = invoke(tmp_path, "coverage", "--evidence", index, "--design", new, isolated=True)
        assert replay.stdout == new_live
        assert f"Specs: {latest / 'specs.tsv'}" in replay.stderr
        assert f"Evidence: {index}" in replay.stderr
    # A different table order describes the same design. Keep the original run order.
    reordered = baseline(tmp_path, "other", [("B", "keep"), ("C-Q", "who retries?"), ("A", "cap")])
    historical = run(tmp_path, "coverage", "--design", reordered, "--evidence",
                     old_run / "evidence.tsv", isolated=True, code=1)
    assert historical == old_live.replace(str(old), str(reordered))
    # Changing the latest pointer does not change a sealed historical batch.
    evidence.write_bytes(b"corrupt")
    assert run(tmp_path, *selected, isolated=True, code=1) == old_live
    assert evidence.read_bytes() == b"corrupt"


@pytest.mark.spec("AUD-08")
def test_replay_never_falls_back_on_bad_evidence(tmp_path):
    old = baseline(tmp_path, "before", [("A", "old")])
    new = baseline(tmp_path, "after", [("A", "new")])
    earlier = archive(tmp_path, old, "r1", ["A"])
    valid = archive(tmp_path, new, "r2", ["A"])
    index = earlier / "evidence.tsv"
    args = ["coverage", "--evidence", index]
    assert "description" in run(tmp_path, *args, "--design", new, code=2)
    assert "--design" in run(tmp_path, *args, code=2)
    assert "--evidence" in run(tmp_path, *args, "--design", old, "--artifacts", earlier, code=2)
    assert "--evidence" in run(tmp_path, "coverage", earlier / "specs.tsv", index,
                               "--design", old, "--evidence", index, code=2)
    assert "missing.tsv" in run(tmp_path, "coverage", "--design", new, "--evidence", "missing.tsv", code=2)
    (earlier / "revision.txt").write_bytes(b"r2")
    assert "checksum" in run(tmp_path, *args, "--design", old, code=2)
    legacy = tmp_path / "legacy.tsv"
    legacy.write_text("A\tcheck\tpass\n", encoding="utf-8")
    assert "header" in run(tmp_path, "coverage", "--design", new, "--evidence", legacy, code=2)
    assert batch(tmp_path) == valid and "Coverage: 1/1" in run(tmp_path, "coverage", "--design", new)


@pytest.mark.spec("AUD-08")
def test_replay_preserves_the_exact_design_filename(tmp_path):
    original = baseline(tmp_path, "v1", [("A", "cap")])
    design = original.rename(original.with_name(" contract.spec.md"))
    index = archive(tmp_path, design, "r1", ["A"]) / "evidence.tsv"
    live = run(tmp_path, "coverage", "--design", design)
    replay = ["coverage", "--evidence", index, "--design"]
    assert run(tmp_path, *replay, design) == live
    assert "source\t contract.spec.md § Product" in live
    assert run(tmp_path, "inspect", design, design, "--revision", "r1", "--evidence", index).endswith(live)
    # A non-canonical row order or CRLF requires parsing the original path too.
    copy = tmp_path / "export.tsv"
    copy.write_bytes((index.parent / "specs.tsv").read_bytes().replace(b"\n", b"\r\n"))
    assert "Design matched" in run(tmp_path, "specs", "check", design, copy)
    design.rename(original)
    assert "source_doc" in run(tmp_path, *replay, original, code=2)
    assert "source_doc" in run(tmp_path, "specs", "check", original, copy, code=2)
