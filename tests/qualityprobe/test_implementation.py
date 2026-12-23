"""Audit an independently recorded inventory against the design and a sealed batch."""
import pytest

from test_acceptance import invoke, run
from test_case_plan import report, verify
from test_inspection import archive, baseline


INVENTORY = "revision\tbehavior_id\tsource\tanchor\tquote\tobservation\n"
MAPPING = "revision\tbehavior_id\tdisposition\ttarget\n"
SMALL = "build\tsmall\trefund.py\tL1-L2\tamount <= 100\tAccept 99\n"
LARGE = "build\tlarge\trefund.py\tL2\tamount <= 100\tReject 101\n"
LIMIT = "build\tlimit\trefund.py\tL2\tamount <= 100\tAccept 100\n"
ALERT = "build\talert\tnotify.py\tL1\tsend()\tSend notification\n"
LOG = "build\tlog\tnotify.py\tL2\tlog()\tLog the notification\n"
LINKS = "build\tsmall\taligned\tA\nbuild\tlarge\taligned\tB\n"
EXCLUDE = "build\talert\texcluded\tSeparate notification feature\n"
CONFLICT = "build\tlimit\tconflict\tB\n"
PENDING = "build\talert\tpending\tC-Q\n"


def project(root, code_root=None):
    source = code_root or root
    (source / "refund.py").write_bytes(b"def accept(amount):\r\n    return amount <= 100\r\n")
    (source / "notify.py").write_bytes(b"send()\nlog()\n")
    current = baseline(root, "current", [("A", "Accept below 100"), ("B", "Reject from 100"),
                                         ("C-Q", "Notify?"), ("D", "【待定：重试】")])
    archive(root, current, "build", ["A", "B"])
    return current


def review(root, inventory, links):
    work = root / ".ai/qualityprobe"
    items = work / "implementation.tsv"
    mapping = work / "implementation-map.tsv"
    items.write_bytes((INVENTORY + inventory).replace("\n", "\r\n").encode())
    mapping.write_bytes((MAPPING + links).encode())
    return ["--implementation", items, "--mapping", mapping]


@pytest.mark.spec("IMPL-01")
def test_links_count_distinct_confirmed_specifications(tmp_path):
    design = project(tmp_path)
    args = ["inspect", design, design, "--revision", "build"]
    no_links = run(tmp_path, *args, *review(tmp_path, "", ""), code=1)
    assert "Implementation links: 0/2" in no_links
    assert sorted(s for s in no_links.splitlines() if s.startswith("MISSING_IMPLEMENTATION")) == [
        "MISSING_IMPLEMENTATION\tA\tAccept below 100", "MISSING_IMPLEMENTATION\tB\tReject from 100"]
    # One aligned and one conflicting observation both refer to B.
    subset = review(tmp_path, LIMIT + LARGE, "build\tlarge\taligned\tB\n" + CONFLICT)
    result = run(tmp_path, *args, *subset, code=1)
    assert "Implementation links: 1/2" in result and "Mapped behaviors: 2/2" in result
    assert result.count("MISSING_IMPLEMENTATION\t") == 1 and "MISSING_IMPLEMENTATION\tA\t" in result
    matched = run(tmp_path, *args, *review(tmp_path, LARGE + SMALL, LINKS), isolated=True)
    assert "Implementation links: 2/2" in matched and "MISSING_IMPLEMENTATION" not in matched
    assert "IMPLEMENTATION_ALIGNED\tsmall\tA\trefund.py:L1-L2\tAccept 99" in matched


@pytest.mark.spec("IMPL-02")
def test_unmapped_behavior_and_exclusion_are_visible(tmp_path):
    design = project(tmp_path)
    args = ["inspect", design, design, "--revision", "build"]
    items = SMALL + ALERT + LARGE
    unmatched = run(tmp_path, *args, *review(tmp_path, items, LINKS), code=1)
    assert "Implementation links: 2/2" in unmatched and "Mapped behaviors: 2/3" in unmatched
    assert "UNMAPPED_BEHAVIOR\talert\t-\tnotify.py:L1\tSend notification" in unmatched
    excluded = run(tmp_path, *args, *review(tmp_path, items, EXCLUDE + LINKS))
    assert "Mapped behaviors: 3/3" in excluded and "UNMAPPED_BEHAVIOR" not in excluded
    assert "IMPLEMENTATION_EXCLUDED\talert\tSeparate notification feature" in excluded
    alone = run(tmp_path, *args, *review(tmp_path, ALERT, EXCLUDE), code=1)
    assert "Implementation links: 0/2" in alone and alone.count("MISSING_IMPLEMENTATION\t") == 2


@pytest.mark.spec("IMPL-03")
def test_conflicts_and_pending_behaviors_block_green_evidence(tmp_path):
    design = project(tmp_path)
    args = ["inspect", design, design, "--revision", "build"]
    for items, links, expected in [
        (SMALL + LIMIT, "build\tsmall\taligned\tA\n" + CONFLICT,
         "IMPLEMENTATION_CONFLICT\tlimit\tB\trefund.py:L2\tAccept 100"),
        (SMALL + LIMIT + LARGE, CONFLICT + LINKS,
         "IMPLEMENTATION_CONFLICT\tlimit\tB\trefund.py:L2\tAccept 100"),
        (SMALL + LARGE + ALERT, LINKS + PENDING,
         "IMPLEMENTATION_PENDING\talert\tC-Q\tnotify.py:L1\tSend notification"),
    ]:
        flags = review(tmp_path, items, links)
        target, expectation = ("C-Q", "Notify?") if PENDING in links else ("B", "Reject from 100")
        for view in ([], ["--problems-only"]):
            result = run(tmp_path, *args, *flags, *view, code=1)
            assert f"{expected}\n  design\t{target}\tcontract.spec.md § Product\t{expectation}" in result
            assert "Implementation links: 2/2" in result
            assert "Coverage: 2/2\nReach: 2/2" in result and "MISSING_IMPLEMENTATION" not in result


@pytest.mark.spec("IMPL-04")
def test_invalid_implementation_tables_and_options_are_rejected(tmp_path):
    design = project(tmp_path)
    args = ["inspect", design, design, "--revision", "build"]
    flags = review(tmp_path, SMALL + LARGE, LINKS)
    for invalid in (flags[:2], flags[2:], ["--code-root", "."], flags + flags[:2],
                    flags + flags[2:], flags + ["--code-root", ".", "--code-root", "."]):
        error = invoke(tmp_path, *args, *invalid, code=2)
        assert not error.stdout and error.stderr
    for path, mutations in [
        (flags[1], [("quote", "bad_header"), ("large", "small"), ("build\tlarge", "old\tlarge"), ("build\t", "build \t"),
                    ("Accept 99", " "), ("Reject 101", "bad\textra")]),
        (flags[3], [("target", "bad_header"), ("large", "small"), ("large", "unknown"),
                    ("build\tlarge", "old\tlarge"), ("build\t", "build \t"), ("aligned\tB", "unknown\tB"),
                    ("aligned\tB", "excluded\t "), ("aligned\tB", "pending\tA"),
                    ("aligned\tB", "conflict\tD"), ("aligned\tA", "aligned\tC-Q"),
                    ("aligned\tA", "aligned\tUNKNOWN"), ("aligned\tB", "pending\tUNKNOWN")]),
    ]:
        valid = path.read_bytes()
        for old, new in mutations:
            path.write_bytes(valid.replace(old.encode(), new.encode()))
            error = invoke(tmp_path, *args, *flags, code=2)
            assert not error.stdout and path.name in error.stderr
        path.write_bytes(valid)
    assert "Mapped behaviors: 2/2" in run(tmp_path, *args, *flags)


@pytest.mark.spec("IMPL-05")
def test_code_citations_are_checked_for_every_behavior(tmp_path):
    source = tmp_path / "source tree"
    source.mkdir()
    design = project(tmp_path, source)
    args = ["inspect", design, design, "--revision", "build", "--code-root", source]
    (tmp_path / "notify.py").write_bytes(b"send()\n")
    items = SMALL + ALERT + LARGE
    assert "Mapped behaviors: 3/3" in run(tmp_path, *args, *review(tmp_path, items, LINKS + EXCLUDE))
    changed_indent = items.replace("amount <= 100", "  amount <= 100")
    assert "quoted text not found" in run(tmp_path, *args, *review(tmp_path, changed_indent, LINKS), code=2)
    paths = ["missing.py", "../notify.py", str(source / "notify.py")]
    try:
        (source / "link.py").symlink_to(tmp_path / "notify.py")
    except OSError:  # Creating symlinks may require additional privileges on Windows.
        pass
    else:
        paths.append("link.py")
    invalid_rows = [ALERT.replace("L1", anchor) for anchor in ("L0", "L2-L1", "L1-L3")]
    invalid_rows.extend(ALERT.replace("notify.py", path) for path in paths)
    for invalid in invalid_rows:
        error = invoke(tmp_path, *args, *review(tmp_path, SMALL + invalid + LARGE, LINKS + EXCLUDE), code=2)
        assert not error.stdout and "implementation.tsv:3" in error.stderr
    (source / "notify.py").write_bytes(b"pass\nsend()\n")
    for links in (LINKS, LINKS + PENDING, LINKS + EXCLUDE):
        error = run(tmp_path, *args, *review(tmp_path, items, links), code=2)
        assert "implementation.tsv:3" in error and "notify.py:L1" in error


@pytest.mark.spec("IMPL-06")
def test_static_review_and_runtime_gates_are_independent(tmp_path):
    design = project(tmp_path)
    prior = baseline(tmp_path, "previous", [("A", "Accept below 90")])
    args = ["inspect", prior, design, "--revision", "build", "--problems-only"]
    flags = review(tmp_path, SMALL + LARGE, LINKS)
    strict = run(tmp_path, *args, *flags, "--require-decisions", code=1)
    assert "Required decision references: 0/1" in strict and "Coverage: 2/2" in strict
    assert "IMPLEMENTATION_ALIGNED" not in strict and "Implementation links: 2/2" in strict
    other = archive(tmp_path, design, "other", ["A", "B"])
    stale = run(tmp_path, *args, *flags, "--evidence", other / "evidence.tsv", code=1)
    assert "REVISION_MISMATCH" in stale and "Coverage:" not in stale and "Reach:" not in stale
    failed = report(tmp_path, "failed.xml", ("A", "", "small", "failure"))
    verify(tmp_path, design, failed, code=1)
    runtime = run(tmp_path, *args, *flags, code=1)
    assert "Coverage: 0/2\nReach: 1/2" in runtime and "FAIL\tA" in runtime and "MISSING\tB" in runtime
    items = LIMIT + ALERT + SMALL + LOG
    mixed = run(tmp_path, *args, *review(tmp_path, items, CONFLICT + PENDING + EXCLUDE.replace("alert", "log")),
                code=1)
    assert all(line in mixed for line in ("MISSING_IMPLEMENTATION\tA", "UNMAPPED_BEHAVIOR\tsmall",
                                          "IMPLEMENTATION_CONFLICT\tlimit", "IMPLEMENTATION_PENDING\talert",
                                          "IMPLEMENTATION_EXCLUDED\tlog\tSeparate notification feature",
                                          "FAIL\tA", "MISSING\tB", "Coverage: 0/2\nReach: 1/2"))
