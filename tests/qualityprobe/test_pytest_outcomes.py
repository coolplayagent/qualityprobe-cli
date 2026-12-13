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


@pytest.mark.spec("RUN-07")
def test_product_assertions_cannot_supply_acceptance_results(tmp_path):
    (tmp_path / "product.py").write_text("""
def internal(value):
    assert value >= 0, "internal invariant"
    return value
""", encoding="utf-8")
    cases = """
import pytest
pytest.register_assert_rewrite("product")
import product

@pytest.mark.spec("OK")
def test_internal_only():
    product.internal(0)

@pytest.mark.spec("ERR")
def test_product_exception():
    assert product.internal(-1) == 0

@pytest.mark.spec("TEST")
def test_observed():
    assert product.internal(5) == 5

@pytest.mark.spec("FAIL")
def test_explicit_failure():
    pytest.fail("missing refund")
"""
    live = verify_and_replay(tmp_path, cases, "OK", "ERR", "TEST", "FAIL")
    assert live.startswith("Coverage: 1/4\nReach: 2/4\n")
    assert "MISSING\tOK\t" in live and "ignored\tpytest.xml test_consumer.py::test_internal_only" in live
    assert "MISSING\tERR\t" in live and "error\tpytest.xml test_consumer.py::test_product_exception" in live
    assert "PASS\tTEST\t" in live and "FAIL\tFAIL\t" in live


@pytest.mark.spec("RUN-10")
def test_product_exception_is_not_an_acceptance_witness(tmp_path):
    source = design(tmp_path, "REFUND")
    before, after = (tmp_path / name for name in ("before.py", "after.py"))
    before.write_text('raise AssertionError("internal invariant")\n', encoding="utf-8")
    after.write_text("amount = 40\n", encoding="utf-8")
    witness = tmp_path / "test_witness.py"
    witness.write_text("""
import os, runpy, pytest

@pytest.mark.spec("REFUND")
def test_amount():
    assert runpy.run_path(os.environ["QUALITYPROBE_TARGET"])["amount"] == 40
""", encoding="utf-8")
    result = run(tmp_path, "challenge", "REFUND", source, witness, before, after, code=1)
    assert result.startswith("NOT_DISTINGUISHED\tREFUND\n")
    replay = replay_challenge_phase(tmp_path, source, result, "before", 1)
    assert "MISSING\tREFUND" in replay and "Reach: 0/1\n" in replay


@pytest.mark.spec("RUN-08")
def test_literal_pass_does_not_hide_missing_business_assertions(tmp_path):
    cases = """
import pytest

@pytest.mark.spec("EMPTY")
def test_placeholder():
    assert True
    assert (True), "no check"
    assert 1
    assert "placeholder"
    assert (
        True
    )

@pytest.mark.spec("REAL")
def test_real():
    assert True
    result = min(2, 1)
    assert result == 1
"""
    live = verify_and_replay(tmp_path, cases, "EMPTY", "REAL")
    assert live.startswith("Coverage: 1/2\nReach: 1/2\n")
    assert "MISSING\tEMPTY\t" in live and "PASS\tREAL\t" in live


@pytest.mark.spec("RUN-11")
def test_mixed_exception_group_preserves_incomplete_witness(tmp_path):
    source = design(tmp_path, "REFUND")
    before, after = (tmp_path / name for name in ("before.py", "after.py"))
    before.write_text("amount = 0\n", encoding="utf-8")
    after.write_text("amount = 40\n", encoding="utf-8")
    witness = tmp_path / "test_witness.py"
    witness.write_text("""
import os, runpy, pytest
try:
    from builtins import ExceptionGroup
except ImportError:
    from exceptiongroup import ExceptionGroup

@pytest.mark.spec("REFUND")
def test_refund():
    result = runpy.run_path(os.environ["QUALITYPROBE_TARGET"])
    try:
        assert result["amount"] == 40
    except AssertionError as failure:
        raise ExceptionGroup("refund checks", [
            ExceptionGroup("amount", [failure]), RuntimeError("receipt service offline")
        ])
""", encoding="utf-8")
    result = run(tmp_path, "challenge", "REFUND", source, witness, before, after, code=1)
    assert result.startswith("NOT_DISTINGUISHED\tREFUND\n")
    replay = replay_challenge_phase(tmp_path, source, result, "before", 1)
    assert "FAIL\tREFUND" in replay and "Reach: 1/1\n" in replay
    assert "  error\tpytest.xml " in replay and "[incomplete]" in replay
    assert "PASS\tREFUND" in replay_challenge_phase(tmp_path, source, result, "after", 0)


@pytest.mark.spec("RUN-09")
def test_exception_groups_keep_independent_verdicts(tmp_path):
    cases = """
import pytest
try:
    from builtins import ExceptionGroup
except ImportError:
    from exceptiongroup import ExceptionGroup


def failed_comparison():
    try:
        assert len("refund") == 7
    except AssertionError as exc:
        return exc


@pytest.mark.spec("MIXED")
def test_both():
    raise ExceptionGroup("checks", [TimeoutError("offline"), ExceptionGroup("nested", [failed_comparison()])])


@pytest.mark.spec("ASSERTIONS")
def test_failed():
    raise ExceptionGroup("checks", [failed_comparison(), failed_comparison()])


@pytest.mark.spec("ERRORS")
def test_error():
    raise ExceptionGroup("checks", [ValueError("bad input"), TimeoutError("offline")])
"""
    live = verify_and_replay(tmp_path, cases, "MIXED", "ASSERTIONS", "ERRORS")
    assert live.startswith("Coverage: 0/3\nReach: 2/3\n")
    assert "FAIL\tMIXED" in live and "FAIL\tASSERTIONS" in live and "MISSING\tERRORS" in live
    assert live.count("[incomplete]") == 1
    assert "error\tpytest.xml test_consumer.py::test_both [incomplete]" in live
    assert "fail\tpytest.xml test_consumer.py::test_both" in live
    assert "error\tpytest.xml test_consumer.py::test_error" in live


@pytest.mark.spec("RUN-12")
def test_pytest_expectations_belong_to_the_calling_module(tmp_path):
    (tmp_path / "product.py").write_text("""
import pytest

def reject():
    raise AssertionError("internal invariant")

def product_self_check():
    with pytest.raises(ValueError):
        pass

def product_failure():
    pytest.fail("internal check")
""", encoding="utf-8")
    cases = """
import pytest
import product

@pytest.mark.spec("EXPLICIT")
def test_fail_called_by_test():
    pytest.fail("expected rejection")

@pytest.mark.spec("NO_ERROR")
def test_no_error():
    with pytest.raises(ValueError, match="over limit") as rejected:
        min(3, 4)
    assert rejected.type is ValueError

@pytest.mark.spec("WRONG_MESSAGE")
def test_wrong_message():
    with pytest.raises(ValueError, match="over limit") as rejected:
        raise ValueError("unknown customer")
    assert rejected.type is ValueError

@pytest.mark.spec("WRONG_WARNING")
def test_absent_warning():
    with pytest.warns(UserWarning) as recorded:
        min(3, 4)
    assert len(recorded) == 1

@pytest.mark.spec("PRODUCT")
def test_product_invariant():
    with pytest.raises(ValueError) as rejected:
        product.reject()
    assert rejected.type is ValueError

@pytest.mark.spec("INTERNAL")
def test_product_uses_pytest():
    product.product_self_check()

@pytest.mark.spec("PRODUCT_FAIL")
def test_product_calls_fail():
    product.product_failure()

@pytest.mark.spec("OK")
def test_expected_error():
    with pytest.raises(ValueError, match="over limit") as rejected:
        raise ValueError("over limit")
    assert rejected.type is ValueError
"""
    live = verify_and_replay(tmp_path, cases, "NO_ERROR", "WRONG_MESSAGE", "WRONG_WARNING",
                             "PRODUCT", "INTERNAL", "PRODUCT_FAIL", "OK", "EXPLICIT")
    assert live.startswith("Coverage: 1/8\nReach: 5/8\n")
    for spec_id in ("NO_ERROR", "WRONG_MESSAGE", "WRONG_WARNING", "EXPLICIT"):
        assert f"FAIL\t{spec_id}\t" in live
    for spec_id in ("PRODUCT", "INTERNAL", "PRODUCT_FAIL"):
        assert f"MISSING\t{spec_id}\t" in live
    assert "PASS\tOK\t" in live
