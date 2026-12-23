"""Freeze the property-scoring defects and an ordinary pytest case across CLI builds."""
import os
import re
import subprocess

import pytest


CASES = '''
import pytest
from hypothesis import Verbosity, given, settings, strategies as st

@st.composite
def amounts(draw, broken=False):
    n = draw(st.just(1))
    assert n < (1 if broken else 2)
    return n

@pytest.mark.spec("GEN")
@given(amounts())
def test_only_generation(n):
    pass

@pytest.mark.spec("BROKEN")
@given(amounts(True))
def test_broken_generator(n):
    assert n == 1

@pytest.mark.spec("LIMIT")
@settings(verbosity=Verbosity.quiet, derandomize=True, deadline=None)
@given(st.integers(min_value=721, max_value=731))
def test_silent_failure(amount):
    actual = int(amount < 500)
    assert actual == 1

@pytest.mark.spec("PLACEHOLDER")
def test_placeholder():
    assert True

@pytest.mark.spec("CHECKED")
def test_comparison():
    assert True
    assert min(100, 101) == 100
'''


@pytest.fixture(scope="module")
def batch(tmp_path_factory):
    root = tmp_path_factory.mktemp("consumer")
    design = "product.spec.md"
    (root / design).write_text(
        "# Product\n\n<!-- qualityprobe:requirements -->\n\n"
        "| ID | Module | Description |\n|---|---|---|\n"
        + "".join(f"| {key} | payment | Check {key} |\n"
                  for key in ("GEN", "BROKEN", "LIMIT", "PLACEHOLDER", "CHECKED")))
    (root / "test_cases.py").write_text(CASES, encoding="utf-8")

    def invoke(*args, code=0):
        result = subprocess.run([os.environ["QUALITYPROBE_TARGET"], *args], cwd=root,
                                capture_output=True, text=True, encoding="utf-8")
        assert result.returncode == code, (args, result)
        return result

    work = root / ".ai/qualityprobe"
    invoke("specs", "export", design, "--output", work / "specs.tsv")
    live = invoke("verify", "--design", design, "--tests", "test_cases.py", code=1)
    fixed = work / re.search(r"^Run evidence: (.+)$", live.stderr, re.M)[1]
    replay = invoke("coverage", "--design", design, "--evidence", fixed, code=1)
    assert replay.stdout == live.stdout
    return live.stdout, (fixed.parent / "pytest.log").read_text(encoding="utf-8")


@pytest.mark.spec("RUN-03")
@pytest.mark.parametrize("spec,kind,node", [
    ("GEN", "ignored", "test_only_generation"),
    ("BROKEN", "error", "test_broken_generator"),
])
def test_generation_cannot_supply_a_business_result(batch, spec, kind, node):
    report, _ = batch
    assert f"MISSING\t{spec}\t" in report
    assert f"  {kind}\tpytest.xml test_cases.py::{node}" in report
    assert f"  pass\tpytest.xml test_cases.py::{node}" not in report


@pytest.mark.spec("RUN-01")
def test_silent_failure_identifies_the_input(batch):
    report, log = batch
    assert "FAIL\tLIMIT\t" in report
    assert "amount=721" in log


@pytest.mark.spec("RUN-08")
def test_placeholder_and_real_comparison(batch):
    report, _ = batch
    assert "MISSING\tPLACEHOLDER\t" in report
    assert "PASS\tCHECKED\t" in report
