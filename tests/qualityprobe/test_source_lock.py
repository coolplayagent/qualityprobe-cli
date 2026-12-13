"""Probe the difference between locating an excerpt and pinning a reviewed version."""
import hashlib

import pytest

from test_acceptance import design, run


def materials(root):
    baseline = design(root, "A", "P-Q")
    source = root / "refund.md"
    source.write_bytes(b"# Refund\r\nAmount is limited.\r\n")
    other = root / "scope.md"
    other.write_text("No alerts.\n", encoding="utf-8")
    pending = root / "retry.md"
    pending.write_text("Allow retry?", encoding="utf-8")
    trace = root / "map.tsv"
    trace.write_text("source\tanchor\tquote\tdisposition\ttarget\n"
                     "refund.md\tL2\tAmount is limited.\tconfirmed\tA\n"
                     "scope.md\tL1\tNo alerts.\texcluded\tout of scope\n"
                     "retry.md\tL1\tAllow retry?\tpending\tP-Q\n"
                     "refund.md\tL1-L2\tAmount is limited.\tconfirmed\tA\n",
                     encoding="utf-8")
    lock = root / ".ai/qualityprobe/source-lock.tsv"
    return baseline, trace, lock, ("specs", "trace", baseline, ".", trace)


@pytest.mark.spec("SPEC-08")
def test_trace_lock_covers_each_referenced_file_without_overwriting(tmp_path):
    _, trace, lock, check = materials(tmp_path)
    run(tmp_path, *check, "--write-lock", "--check-lock", code=2)
    assert not (tmp_path / "--check-lock").exists()
    original = trace.read_bytes()
    trace.write_bytes(original.replace(b"limited", b"unlimited"))
    write = (*check, "--write-lock", lock)
    assert "quoted text not found" in run(tmp_path, *write, code=2)
    assert not lock.exists()
    trace.write_bytes(original)
    assert "4 rows, 2 specifications" in run(tmp_path, *write, isolated=True)
    lines = lock.read_text(encoding="utf-8").splitlines()
    assert lines[0] == "kind\tpath\tsha256" and len(lines) == 6
    expected = {("design", "specs.tsv"): tmp_path / ".ai/qualityprobe/specs.tsv",
                ("trace", "source-trace.tsv"): trace}
    for source in ("refund.md", "scope.md", "retry.md"):
        expected["source", source] = tmp_path / source
    assert set(lines[1:]) == {f"{kind}\t{path}\t{hashlib.sha256(file.read_bytes()).hexdigest()}"
                              for (kind, path), file in expected.items()}
    lock.write_bytes(b"previous review")
    assert lock.name in run(tmp_path, *write, code=2)
    assert lock.read_bytes() == b"previous review"


@pytest.mark.spec("SPEC-09")
def test_trace_lock_detects_drift_outside_quotes_and_preserves_old_record(tmp_path):
    baseline, trace, lock, check = materials(tmp_path)
    run(tmp_path, *check, "--write-lock", lock)
    reviewed = lock.read_bytes()
    validate = (*check, "--check-lock", lock)
    for path, replacement, label in [
        (tmp_path / "refund.md", b"\r\nNo mutation on rejection.", "refund.md"),
        (tmp_path / "scope.md", b"Except refunds.", "scope.md"),
        (tmp_path / "retry.md", b" On timeout.", "retry.md"),
        (trace, b"\n", "source-trace.tsv"),
        (baseline, None, "specs.tsv"),
    ]:
        original = path.read_bytes()
        path.write_bytes(original + replacement if replacement else original.replace(b"Accept A", b"Change A"))
        assert "4 rows" in run(tmp_path, *check)
        error = run(tmp_path, *validate, code=2, isolated=True)
        assert label in error and "changed" in error
        assert lock.read_bytes() == reviewed
        path.write_bytes(original)
        assert "4 rows" in run(tmp_path, *validate, isolated=True)
    for path in [tmp_path / "refund.md", trace]:
        original = path.read_bytes()
        unix = original.replace(b"\r\n", b"\n")
        path.write_bytes(unix if original != unix else unix.replace(b"\n", b"\r\n"))
        assert "4 rows" in run(tmp_path, *check)
        assert "changed" in run(tmp_path, *validate, code=2)
        assert lock.read_bytes() == reviewed
        path.write_bytes(original)
    source = tmp_path / "refund.md"
    source.write_bytes(source.read_bytes().replace(b"limited", b"unlimited"))
    assert "quoted text not found" in run(tmp_path, *validate, code=2)
    source.write_bytes(source.read_bytes().replace(b"unlimited", b"limited"))
    lock.write_bytes(reviewed + reviewed.splitlines()[1] + b"\n")
    assert "duplicate" in run(tmp_path, *validate, code=2)
