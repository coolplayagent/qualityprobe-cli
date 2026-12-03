"""Exercise pytest case outcomes through an installed CLI and its offline replay."""
from pathlib import Path

import pytest

from test_acceptance import design, run


def verify_and_replay(project, cases, *specs):
    source = design(project, *specs)
    test_file = project / "test_consumer.py"
    test_file.write_text(cases, encoding="utf-8")
    live = run(project, "verify", "--design", source, "--tests", test_file, code=1)
    assert run(project, "coverage", "--design", source, code=1) == live
    return live


def replay_challenge_phase(project, source, result, phase, code):
    line = next(line for line in result.splitlines() if line.startswith(phase + "\t"))
    archive = Path(line.split("\t", 2)[2])
    return run(project, "coverage", archive / "specs.tsv", archive / "evidence.tsv",
               "--design", source, code=code)


@pytest.mark.spec("COV-02")
def test_subtests_keep_failed_skipped_and_incomplete_assertions(tmp_path):
    cases = """
import pytest

@pytest.mark.spec("REFUND")
def test_refund(subtests):
    for requested in (20, 40):
        with subtests.test(requested=requested):
            amount = min(requested, 20)
            assert amount == requested

@pytest.mark.parametrize("available,check_balance", [
    pytest.param(None, False, id="skip", marks=pytest.mark.spec("SKIPPED")),
    pytest.param(None, True, id="partial", marks=pytest.mark.spec("PARTIAL")),
    pytest.param(False, False, id="error", marks=pytest.mark.spec("UNAVAILABLE")),
    pytest.param(False, True, id="interrupted", marks=pytest.mark.spec("INTERRUPTED")),
    pytest.param(True, True, id="complete", marks=pytest.mark.spec("COMPLETE")),
])
def test_account(subtests, available, check_balance):
    with subtests.test(operation="receipt"):
        if check_balance:
            balance = 20
            assert balance > 0
        if available is None:
            pytest.skip("receipts disabled")
        if not available:
            raise RuntimeError("receipt service unavailable")
        receipt = 20
        assert receipt == balance
"""
    live = verify_and_replay(tmp_path, cases, "REFUND", "SKIPPED", "PARTIAL",
                             "UNAVAILABLE", "INTERRUPTED", "COMPLETE")
    assert live.startswith("Coverage: 1/6\nReach: 4/6\n")
    assert "FAIL\tREFUND\t" in live
    assert "PASS\tCOMPLETE\t" in live
    for spec in ("SKIPPED", "PARTIAL", "UNAVAILABLE", "INTERRUPTED"):
        assert f"MISSING\t{spec}\t" in live
    for case, outcome in (("skip", "ignored"), ("partial", "ignored"), ("partial", "pass"),
                          ("error", "error"), ("interrupted", "error"), ("interrupted", "pass")):
        assert f"{outcome}\tpytest.xml test_consumer.py::test_account[{case}]" in live


@pytest.mark.spec("RUN-03")
def test_fixture_setup_never_supplies_a_business_assertion(tmp_path):
    cases = """
import pytest

@pytest.fixture
def unavailable():
    assert False, "test transport unavailable"

@pytest.fixture
def ready():
    port = 443
    assert port > 0
    return port

@pytest.mark.spec("EAGER")
def test_eager(unavailable):
    assert unavailable == 443

@pytest.mark.spec("LAZY")
def test_lazy(request):
    port = request.getfixturevalue("unavailable")
    assert port == 443

@pytest.mark.spec("FIXTURE_ONLY")
def test_setup_only(request):
    request.getfixturevalue("ready")

@pytest.mark.spec("BUSINESS")
def test_business(request):
    port = request.getfixturevalue("ready")
    assert port == 443
"""
    live = verify_and_replay(tmp_path, cases, "EAGER", "LAZY", "FIXTURE_ONLY", "BUSINESS")
    assert live.startswith("Coverage: 1/4\nReach: 1/4\n")
    for spec in ("EAGER", "LAZY", "FIXTURE_ONLY"):
        assert f"MISSING\t{spec}\t" in live
    assert "PASS\tBUSINESS\t" in live
    for case in ("test_eager", "test_lazy"):
        assert f"error\tpytest.xml test_consumer.py::{case}" in live


@pytest.mark.spec("RUN-05")
def test_challenge_cannot_distinguish_a_fixture_setup_failure(tmp_path):
    source = design(tmp_path, "REFUND")
    before, after = (tmp_path / name for name in ("before.py", "after.py"))
    for target, ready in ((before, False), (after, True)):
        target.write_text(f"transport_ready = {ready}\ndef refund(requested): return requested\n",
                          encoding="utf-8")
    witness = tmp_path / "test_witness.py"
    witness.write_text("""
import os
import runpy
import pytest

@pytest.fixture
def client():
    api = runpy.run_path(os.environ["QUALITYPROBE_TARGET"])
    assert api["transport_ready"], "test transport unavailable"
    return api["refund"]

@pytest.mark.spec("REFUND")
def test_amount(request):
    refund = request.getfixturevalue("client")
    assert refund(40) == 40
""", encoding="utf-8")
    result = run(tmp_path, "challenge", "REFUND", source, witness, before, after, code=1)
    assert result.splitlines()[0] == "NOT_DISTINGUISHED\tREFUND"
    for phase, status, reach, code in (("before", "MISSING", 0, 1), ("after", "PASS", 1, 0)):
        replay = replay_challenge_phase(tmp_path, source, result, phase, code)
        assert f"{status}\tREFUND\t" in replay
        assert f"Reach: {reach}/1\n" in replay


@pytest.mark.spec("RUN-05")
@pytest.mark.parametrize("receipt,incomplete", [
    pytest.param("disabled", "ignored", id="skip"),
    pytest.param("offline", "error", id="error"),
    pytest.param(40, None, id="complete"),
])
def test_challenge_requires_complete_subtest_evidence(tmp_path, receipt, incomplete):
    source = design(tmp_path, "REFUND")
    before, after = (tmp_path / name for name in ("before.py", "after.py"))
    before.write_text(f"amount = 20\nreceipt = {receipt!r}\n", encoding="utf-8")
    after.write_text("amount = 40\nreceipt = 40\n", encoding="utf-8")
    witness = tmp_path / "test_witness.py"
    witness.write_text("""
import os
import runpy
import pytest

@pytest.mark.spec("REFUND")
def test_amount_and_receipt(subtests):
    payment = runpy.run_path(os.environ["QUALITYPROBE_TARGET"])
    with subtests.test(operation="refund"):
        assert payment["amount"] == 40
    with subtests.test(operation="receipt"):
        if payment["receipt"] == "disabled":
            pytest.skip("receipts disabled")
        if payment["receipt"] == "offline":
            raise RuntimeError("receipt service unavailable")
        assert payment["receipt"] == 40
""", encoding="utf-8")
    verdict, exit_code = ("NOT_DISTINGUISHED", 1) if incomplete else ("DISTINGUISHED", 0)
    result = run(tmp_path, "challenge", "REFUND", source, witness, before, after, code=exit_code)
    assert result.splitlines()[0] == f"{verdict}\tREFUND"
    for phase, status, code in (("before", "FAIL", 1), ("after", "PASS", 0)):
        replay = replay_challenge_phase(tmp_path, source, result, phase, code)
        assert f"{status}\tREFUND\t" in replay and "Reach: 1/1\n" in replay
        if phase == "before" and incomplete:
            assert f"  {incomplete}\tpytest.xml " in replay
