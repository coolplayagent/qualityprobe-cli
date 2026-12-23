"""Independently exercise the installed CLI with generated specification IDs."""
import os
import subprocess
import tempfile
from pathlib import Path

import pytest
from hypothesis import given, settings, strategies as st


@pytest.mark.spec("A")
@pytest.mark.probe_example("duplicate receipts", ids=[2, 1, 1])
@settings(max_examples=20, deadline=None)
@given(st.lists(st.integers(1, 9), min_size=1, max_size=15))
def test_duplicate_and_reordered_receipts(ids):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        unique = set(ids)
        (root / "s.tsv").write_text("".join(f"{n}\tItem {n}\n" for n in sorted(unique)))
        rows = [f"{n}\tcase\tpass\n" for n in ids if n % 2]
        observed = []
        for records in (rows, rows[::-1] + rows):
            (root / "e.tsv").write_text("".join(records))
            run = subprocess.run([os.environ["QUALITYPROBE_CLI"], "coverage", "s.tsv", "e.tsv"],
                                 cwd=tmp, capture_output=True, text=True)
            count = sum(n % 2 for n in unique)
            assert run.returncode == int(count < len(unique))
            assert run.stdout.splitlines()[0] == f"Coverage: {count}/{len(unique)}"
            observed.append(run.stdout)
        assert observed[0] == observed[1]
