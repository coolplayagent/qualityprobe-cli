"""Use the public CLI to inspect evidence from an independent consumer project."""
import xml.etree.ElementTree as ET

import pytest

from test_acceptance import batch, run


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
