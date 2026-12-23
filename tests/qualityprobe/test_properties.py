"""Check property verdicts and counterexamples using the installed CLI."""
import os
import re
import subprocess
import sys

import pytest

from test_acceptance import design, invoke, run
from test_case_plan import HEADER, write_plan
from test_pytest_outcomes import replay_challenge_phase


CASES = r'''
import pytest
from hypothesis import Phase, Verbosity, assume, example, given, settings, strategies as st

pytest.register_assert_rewrite("product")
import product

small = settings(derandomize=True, max_examples=5, deadline=None)
explicit = settings(phases=(Phase.explicit,), report_multiple_bugs=True, deadline=None)

@st.composite
def amounts(draw, broken=False):
    amount = draw(st.just(100))
    assert amount < (100 if broken else 101)
    return amount

@pytest.mark.spec("GEN")
@small
@given(amounts())
def test_generator_only(amount):
    pass

@pytest.mark.spec("GEN-ERROR")
@small
@given(amounts(True))
def test_broken_generator(amount):
    assert amount == 100

@pytest.mark.spec("DRAW")
@small
@given(st.data())
def test_draw_inside_body(data):
    data.draw(amounts())

@pytest.mark.spec("DRAW-ERROR")
@small
@given(st.data())
def test_broken_draw_inside_body(data):
    data.draw(amounts(True))

@pytest.mark.spec("DISCARD")
@small
@given(st.booleans())
def test_only_discarded_checked(valid):
    if not valid:
        assert product.refund(99) == "accepted"
    assume(valid)

@pytest.mark.spec("REAL")
@small
@given(st.booleans())
def test_valid(valid):
    assume(valid)
    assert product.refund(99) == "accepted"

@pytest.mark.spec("SELF")
@small
@given(st.just(99))
def test_product_only(amount):
    product.refund(amount)
    assert True

@pytest.mark.spec("ERROR")
@small
@given(st.just(-1))
def test_product_error(amount):
    assert product.refund(amount) == "rejected"

@pytest.mark.spec("PARTIAL")
@pytest.mark.parametrize("gap", [100, 101])
@explicit
@example(amount=100)
@example(amount=101)
@given(amount=st.integers(100, 1000))
def test_boundary(gap, amount):
    if amount != gap:
        assert product.refund(amount) == "accepted"

@pytest.mark.spec("BOTH")
@explicit
@example(amount=100)
@example(amount=101)
@given(amount=st.integers(100, 1000))
def test_failure_and_gap(amount):
    if amount == 101:
        assert product.refund(amount) == "rejected"

@pytest.mark.spec("INTERRUPTED")
@small
@given(st.just(99))
def test_interrupted(amount):
    assert product.refund(amount) == "accepted"
    raise RuntimeError("lost connection")

@pytest.mark.spec("LIMIT")
@settings(derandomize=True, verbosity=Verbosity.quiet, max_examples=10, deadline=None)
@given(amount=st.integers(100, 1000))
def test_limit(amount):
    actual = product.refund(amount)
    assert isinstance(actual, str)
    assert actual == "rejected", f"expected=rejected actual={actual}"

@pytest.mark.spec("MULTIPLE")
@explicit
@example(amount=100)
@example(amount=101)
@given(amount=st.integers(100, 1000))
def test_two_violations(amount):
    actual = product.refund(amount)
    if amount == 100:
        assert actual == "rejected", "equal\nboundary"
    else:
        pytest.fail("over limit\x1b[31m")
'''


@pytest.fixture(scope="module")
def properties(tmp_path_factory):
    root = tmp_path_factory.mktemp("consumer")
    ids = re.findall(r'@pytest.mark.spec\("([^"]+)"\)', CASES)
    source = design(root, *ids)
    test = root / "test_property.py"
    test.write_text(CASES, encoding="utf-8")
    (root / "product.py").write_text("""
def refund(amount):
    assert amount >= 0
    return "accepted"
""", encoding="utf-8")
    plan = write_plan(root, *(f"PARTIAL\tpytest\t\ttest_property.py::test_boundary[{n}]"
                              for n in (100, 101)))
    live = invoke(root, "verify", "--design", source.name, "--tests", test, "--revision", "one",
                  "--case-plan", plan, code=1)
    archive = root / ".ai/qualityprobe" / re.search(r"^Run evidence: (.+)$", live.stderr, re.M)[1]
    return root, source, archive, live.stdout


def section(report, spec):
    body = report.split(f"\t{spec}\tAccept {spec}\n", 1)[1]
    return re.split(r"^(?:PASS|MISSING|FAIL)\t", body, maxsplit=1, flags=re.M)[0]


@pytest.mark.spec("PROP-01")
def test_generation_and_discarded_assertions_do_not_count(properties):
    _, _, _, report = properties
    for spec in ("GEN", "GEN-ERROR", "DRAW", "DRAW-ERROR", "DISCARD", "SELF", "ERROR"):
        assert f"MISSING\t{spec}\t" in report
        details = section(report, spec)
        assert "checked=0\t" in details and "  pass\t" not in details
        assert "counterexample" not in details
        assert ("  error\t" in details) == ("ERROR" in spec)
    assert "PASS\tREAL\t" in report
    assert "checked=1\tunchecked=0" in section(report, "REAL")


@pytest.mark.spec("PROP-02")
def test_each_returned_example_needs_an_assertion(properties):
    root, _, evidence, report = properties
    assert report.startswith("Coverage: 1/13\nReach: 6/13\n")
    assert "Required bindings present: 2/2" in report
    assert "MISSING\tPARTIAL\t" in report
    details = section(report, "PARTIAL")
    for n in (100, 101):
        assert f"::test_boundary[{n}]\tchecked=1\tunchecked=1\n  unchecked\tamount={n}\n" in details
        assert f"::test_boundary[{n}] [call]" in details
    assert "FAIL\tBOTH\t" in report
    assert "ignored\tpytest.xml test_property.py::test_failure_and_gap [incomplete]" in report
    assert "unchecked\tamount=100" in section(report, "BOTH")
    assert "counterexample\tamount=101" in section(report, "BOTH")
    assert "MISSING\tINTERRUPTED\t" in report
    assert "test_interrupted [call]" in section(report, "INTERRUPTED")
    bindings = run(root, "cases", "export", evidence, isolated=True)
    assert bindings.startswith(HEADER)
    assert len(bindings.splitlines()[1:]) == 14
    assert bindings.count("PARTIAL\tpytest\t\t") == 2


@pytest.mark.spec("PROP-03")
def test_final_counterexamples_keep_input_and_observed_difference(properties):
    _, _, evidence, report = properties
    details = section(report, "LIMIT")
    assert "FAIL\tLIMIT\t" in report and "design.spec.md § Product / Behaviour" in details
    assert details.count("  counterexample\t") == 1
    assert "  counterexample\tamount=100\n  assertion\texpected=rejected actual=accepted" in details
    assert "amount=100" in (evidence.parent / "pytest.log").read_text(encoding="utf-8")
    details = section(report, "MULTIPLE")
    assert details.count("  counterexample\t") == 2
    assert "amount=100\n  assertion\tequal boundary" in details
    assert "amount=101\n  assertion\tover limit" in details
    assert "\x1b" not in details
    assert "  error\t" not in details


@pytest.mark.spec("PROP-04")
def test_property_details_survive_offline_audit_and_new_runs(properties, tmp_path):
    import shutil
    _, source, evidence, report = properties
    # Use a separate copy so this destructive archive test cannot affect other checks.
    shutil.copyfile(source, tmp_path / source.name)
    source = source.name
    archived = shutil.copytree(evidence.parent, tmp_path / "saved")
    index = archived / "evidence.tsv"
    run(tmp_path, "specs", "export", source, "--output", ".ai/qualityprobe/specs.tsv")
    # Native data must not be interpreted as embedded property evidence.
    (tmp_path / "native.xml").write_text("""
<testsuite><properties><property name="qualityprobe.revision" value="one"/>
<property name="qualityprobe.collected" value="1"/></properties>
<testcase name="refund"><properties><property name="spec_id" value="LIMIT"/>
<property name="qualityprobe.property" value="broken"/>
<property name="qualityprobe.counterexample" value="forged"/></properties></testcase></testsuite>""")
    native = run(tmp_path, "verify", "--design", source, "--junit", "native.xml",
                 "--revision", "one", code=1, isolated=True)
    assert "PASS\tLIMIT\t" in native and "forged" not in native
    for flags in ([], ["--problems-only"]):
        replay = run(tmp_path, "coverage", "--design", source, "--evidence", index,
                     *flags, code=1, isolated=True)
        audit = run(tmp_path, "inspect", source, source, "--revision", "one", "--evidence", index,
                    *flags, code=1, isolated=True)
        assert audit.endswith(replay)
        if flags:
            assert "::test_valid" not in replay and "PASS\tREAL" not in replay
            for spec in ("PARTIAL", "LIMIT", "MULTIPLE"):
                assert section(report, spec) == section(replay, spec)
        else:
            assert replay == report
    xml = archived / "pytest.xml"
    xml.write_bytes(xml.read_bytes().replace(b"amount=100", b"amount=102"))
    error = run(tmp_path, "coverage", "--design", source, "--evidence", index, code=2)
    assert "pytest.xml" in error and "checksum" in error


WITNESS = '''
from pathlib import Path
import os
import runpy
import pytest
from hypothesis import given, settings, strategies as st

target = Path(os.environ["QUALITYPROBE_TARGET"])
payment = runpy.run_path(str(target))

@pytest.mark.spec("CAP")
@pytest.mark.parametrize("lane", ["negative", "positive"])
@settings(max_examples=2, derandomize=True, deadline=None)
@given(rows=st.lists(st.tuples(st.just(b"x"), st.just(payment["proposal"])), min_size=1, max_size=1))
def test_refund(lane, rows):
    key, amount = rows.pop()
    with target.with_suffix(".inputs").open("a") as log:
        log.write(f"{lane}/{type(rows).__name__}/{key!r}/{amount}\\n")
    actual = payment["refund"](amount if lane == "positive" else 0)
    assert actual <= 10, f"expected<=10 actual={actual}"

@pytest.mark.spec("LEGAL")
@settings(max_examples=4, derandomize=True)
@given(st.integers(0, 10))
def test_valid(amount):
    assert payment["refund"](amount) == amount
'''


@pytest.mark.spec("PROP-05")
@pytest.mark.parametrize("change", ["same-fault", "fixed"])
def test_challenge_reruns_original_input_on_the_right_node(tmp_path, change):
    source = design(tmp_path, "CAP", "LEGAL")
    before, after = tmp_path / "before.py", tmp_path / "after.py"
    before.write_text("proposal = 18\ndef refund(x): return x\n")
    fixed = change == "fixed"
    implementation = "min(10, x)" if fixed else "int(x)"
    after.write_text(f"proposal = 9\ndef refund(x): return {implementation}\n")
    test = tmp_path / "test_witness.py"
    test.write_text(WITNESS, encoding="utf-8")
    original = test.read_bytes()
    report = run(tmp_path, "challenge", "CAP", source, test, before, after,
                 "--preserve", "LEGAL", code=int(not fixed))
    assert test.read_bytes() == original
    assert report.startswith(("DISTINGUISHED" if fixed else "NOT_DISTINGUISHED") + "\tCAP\n")
    assert "PRESERVED\tLEGAL\tbefore=Pass\tafter=Pass" in report
    assert "counterexample\trows=[(b'x', 18)]" in report and "expected<=10 actual=18" in report
    observed = after.with_suffix(".inputs").read_text().splitlines()
    assert "positive/list/b'x'/18" in observed
    assert "negative/list/b'x'/18" not in observed
    old = replay_challenge_phase(tmp_path, source, report, "before", 1)
    new = replay_challenge_phase(tmp_path, source, report, "after", int(not fixed))
    assert "FAIL\tCAP\t" in old and "counterexample\trows=[(b'x', 18)]" in old
    if fixed:
        assert "PASS\tCAP\t" in new and "rechecked\t1" in new
        assert "positive/list/b'x'/9" in observed
    else:
        assert "FAIL\tCAP\t" in new and "counterexample\trows=[(b'x', 18)]" in new
    assert "UNVERIFIED_COUNTEREXAMPLE" not in report


@pytest.mark.spec("PROP-06")
def test_other_values_never_substitute_for_unchecked_counterexamples(tmp_path):
    source = design(tmp_path, "CAP")
    before, after = tmp_path / "before.py", tmp_path / "after.py"
    before.write_text("proposal = True\ndef refund(x): return 18\n")
    after.write_text("proposal = 1\ndef refund(x): return 10\n")
    test = tmp_path / "test_witness.py"
    test.write_text('''
from datetime import date
import os, runpy, pytest
from hypothesis import Phase, assume, given, settings, strategies as st
payment = runpy.run_path(os.environ["QUALITYPROBE_TARGET"])
once = settings(max_examples=1, phases=(Phase.generate,), deadline=None)

@pytest.mark.spec("CAP")
@once
@given(arg=st.just(payment["proposal"]))
def test_different_type(arg):
    assert payment["refund"](arg) <= 10

@pytest.mark.spec("CAP")
@once
@given(day=st.just(date(2025, 1, 1)))
def test_not_portable(day):
    assert payment["refund"](day) <= 10

@pytest.mark.spec("CAP")
@given(arg=st.just(payment["proposal"]))
def test_old_input_discarded(arg):
    assume(type(arg) is type(payment["proposal"]))
    assert payment["refund"](arg) <= 10

@pytest.mark.spec("CAP")
@once
@given(arg=st.just(11))
def test_same_input_without_explicit_phase(arg):
    assert payment["refund"](arg) <= 10
''', encoding="utf-8")
    result = run(tmp_path, "challenge", "CAP", source, test, before, after, code=1)
    assert result.startswith("NOT_DISTINGUISHED\tCAP\n")
    assert "before\tFail\t" in result and "after\tPass\t" in result
    gaps = [row for row in result.splitlines() if row.startswith("UNVERIFIED_COUNTEREXAMPLE\t")]
    assert len(gaps) == 4
    assert any("::test_different_type\targ=True" in row for row in gaps)
    assert any("::test_old_input_discarded\targ=True" in row for row in gaps)
    assert any("::test_not_portable\t" in row for row in gaps)
    assert any("::test_same_input_without_explicit_phase\targ=11" in row for row in gaps)


@pytest.mark.spec("PROP-05")
def test_replay_keeps_the_callers_keyword_order(tmp_path):
    source = design(tmp_path, "ORDER")
    before, after = tmp_path / "old.py", tmp_path / "new.py"
    for target, amount in [(before, 101), (after, 102)]:
        target.write_text(f'''proposal = {amount}
def accept(values):
    return list(values) != ["z", "a"] or values["z"] != 101
''')
    test = tmp_path / "test_order.py"
    test.write_text('''
import os, pytest, runpy
from hypothesis import given, strategies as st
api = runpy.run_path(os.environ["QUALITYPROBE_TARGET"])

@pytest.mark.spec("ORDER")
@given(z=st.just(api["proposal"]), a=st.just(2))
def test_fields(**values):
    assert api["accept"](values)
''')
    result = run(tmp_path, "challenge", "ORDER", source, test, before, after, code=1)
    assert result.startswith("NOT_DISTINGUISHED\tORDER\n")
    assert result.count("counterexample\tz=101, a=2") == 2
    assert "after\tFail\t" in result


@pytest.mark.spec("PROP-05")
def test_recheck_all_distinct_inputs_with_nested_types(tmp_path):
    source = design(tmp_path, "POST")
    before, after = tmp_path / "old.py", tmp_path / "new.py"
    proposals = [
        {("b", 2): [None, False, b"\x00\xff", "a\tb\nc"], "a": -0.0},
        {3: (True, 2**80, 0.125, "退款"), b"key": []},
    ]
    before.write_text(f"inputs = {proposals!r}\ndef post(data): return not data\n", encoding="utf-8")
    after.write_text("inputs = [{}, {}]\ndef post(data): return True\n", encoding="utf-8")
    test = tmp_path / "test_replay.py"
    test.write_text('''
from pathlib import Path
import os, pytest, runpy
from hypothesis import example, given, strategies as st

target = Path(os.environ["QUALITYPROBE_TARGET"])
api = runpy.run_path(str(target))

@pytest.mark.spec("POST")
@example(data=api["inputs"][0])
@example(data=api["inputs"][1])
@given(data=st.just({}))
def test_post(data):
    with target.with_suffix(".inputs").open("a", encoding="utf-8") as log:
        log.write(repr(data) + "\\n")
    accepted = api["post"](data)
    data.clear()
    assert accepted
''', encoding="utf-8")
    result = run(tmp_path, "challenge", "POST", source, test, before, after)
    assert result.startswith("DISTINGUISHED\tPOST\n")
    assert result.count("  counterexample\t") == 2
    assert "  rechecked\t2\n" in result
    for target in (before, after):
        observed = target.with_suffix(".inputs").read_text(encoding="utf-8").splitlines()
        for proposal in proposals:
            assert repr(proposal) in observed


@pytest.mark.spec("PROP-08")
def test_rewrite_isolation_and_other_assertion_hooks(tmp_path):
    source = design(tmp_path, "A")
    test = tmp_path / "test_plugin.py"
    test.write_text('''
import pytest
from hypothesis import given, strategies as st

@pytest.mark.spec("A")
@given(st.just(100))
def test_boundary(amount):
    actual = "rejected"
    assert amount == 100
    assert actual == "rejected"
''')
    (tmp_path / "conftest.py").write_text('''
from pathlib import Path
def pytest_assertion_pass(item, orig):
    if item.name == "test_boundary" and orig.startswith(("amount", "actual")):
        with Path("observed.txt").open("a") as log:
            log.write(orig + "\\n")
''')
    # Populate an ordinary pytest cache without assertion-pass instrumentation.
    env = os.environ.copy()
    env.pop("PYTHONDONTWRITEBYTECODE", None)
    env.pop("PYTHONPYCACHEPREFIX", None)
    env["HYPOTHESIS_STORAGE_DIRECTORY"] = str(tmp_path / ".ai/qualityprobe/cache/hypothesis")
    subprocess.run([sys.executable, "-m", "pytest", "-q", "-o", "enable_assertion_pass_hook=false",
                    test.name], cwd=tmp_path, env=env, check=True)
    assert not (tmp_path / "observed.txt").exists()
    result = run(tmp_path, "verify", "--design", source, "--tests", test)
    assert "PASS\tA\t" in result and "checked=1\tunchecked=0" in result
    assert (tmp_path / "observed.txt").read_text().splitlines() == [
        "amount == 100", 'actual == "rejected"']
    test.write_text(test.read_text().replace('actual = "rejected"', 'actual = "accepted"'))
    result = run(tmp_path, "verify", "--design", source, "--tests", test, code=1)
    assert "FAIL\tA\t" in result and "counterexample\tamount=100" in result
    assert "assert 'accepted' == 'rejected'" in result


REQUIRED = '''
from pathlib import Path
import pytest
from hypothesis import Phase, assume, given, settings, strategies as st


@pytest.mark.spec("LIMIT")
@pytest.mark.probe_example("at limit", amount=100)
@pytest.mark.probe_example("above", amount=101)
@given(amount=st.just(102))
def test_reject(amount):
    actual = "rejected" if amount > 100 else "accepted"
    assert actual == "rejected"

@pytest.mark.spec("FILTER")
@pytest.mark.probe_example("at limit", amount=100)
@given(amount=st.just(101))
def test_filtered(amount):
    assume(amount > 100)
    assert amount > 99

@pytest.mark.spec("PHASE")
@pytest.mark.probe_example("boolean", value=True)
@pytest.mark.probe_example("same value", value=1)
@settings(phases=(Phase.generate,))
@given(value=st.just(1))
def test_disabled(value):
    assert value >= 1

@pytest.mark.spec("UNCHECKED")
@pytest.mark.probe_example("at limit", amount=100)
@given(amount=st.just(101))
def test_unchecked(amount):
    if amount > 100:
        assert amount >= 100

@pytest.mark.spec("SKIP")
@pytest.mark.skip(reason="offline")
@pytest.mark.probe_example("at limit", amount=100)
@given(amount=st.just(101))
def test_skipped(amount):
    assert amount >= 100

@pytest.mark.spec("XFAIL")
@pytest.mark.xfail(reason="not yet accepted")
@pytest.mark.probe_example("at limit", amount=100)
@given(amount=st.just(101))
def test_expected_failure(amount):
    assert amount == 100

class TestKeywords:
    @pytest.mark.spec("KWARGS")
    @pytest.mark.probe_example("preserve spaces", text="x  y")
    @given(text=st.just("x y"))
    def test_whitespace(self, **values):
        assert len(values["text"]) >= 3

class TestAmounts:
    @staticmethod
    @pytest.mark.spec("OK")
    @pytest.mark.parametrize("country", ["US", "FR"])
    @pytest.mark.probe_example("empty", items=[], token=b"id")
    @given(items=st.just([10]), token=st.just(b"more"))
    def test_post(country, items, token):
        with Path("inputs.txt").open("a") as log:
            log.write(f"{country} {items!r} {token!r}\\n")
        assert sum(items) < 100
'''


@pytest.fixture(scope="module")
def required_examples(tmp_path_factory):
    root = tmp_path_factory.mktemp("named")
    source = design(root, "LIMIT", "FILTER", "PHASE", "UNCHECKED", "SKIP", "XFAIL", "KWARGS", "OK")
    test = root / "test_examples.py"
    test.write_text(REQUIRED, encoding="utf-8")
    result = invoke(root, "verify", "--design", source, "--tests", test, code=1)
    evidence = root / ".ai/qualityprobe" / re.search(r"^Run evidence: (.+)$", result.stderr, re.M)[1]
    return root, source, evidence, result.stdout


@pytest.mark.spec("PROP-12")
def test_required_boundaries_reach_the_product_and_show_results(required_examples):
    root, source, evidence, result = required_examples
    assert run(root, "coverage", "--design", source, "--evidence", evidence, code=1) == result
    assert "FAIL\tLIMIT\t" in result
    assert "example\tFAIL\tat limit\tamount=100" in section(result, "LIMIT")
    assert "example\tPASS\tabove\tamount=101" in section(result, "LIMIT")
    assert "example\tPASS\tpreserve spaces\ttext='x  y'" in section(result, "KWARGS")
    assert "PASS\tOK\t" in result
    assert section(result, "OK").count("example\tPASS\tempty\titems=[], token=b'id'") == 2
    calls = (root / "inputs.txt").read_text().splitlines()
    assert sorted(calls) == sorted(f"{country} {values}" for country in ("US", "FR")
                                   for values in ("[] b'id'", "[10] b'more'"))
    summary = run(root, "coverage", "--design", source, "--evidence", evidence,
                  "--problems-only", code=1, isolated=True)
    assert "TestAmounts" not in summary and "example\tFAIL\tat limit\tamount=100" in summary


@pytest.mark.spec("PROP-13")
def test_filtered_and_unobserved_required_examples_are_missing(required_examples):
    _, _, _, result = required_examples
    assert result.startswith("Coverage: 2/8\nReach: 6/8\n")
    for spec in ("FILTER", "UNCHECKED", "SKIP", "XFAIL"):
        assert f"MISSING\t{spec}\t" in result
        assert "example\tMISSING\tat limit\tamount=100" in section(result, spec)
    assert "MISSING\tPHASE\t" in result
    assert "example\tMISSING\tboolean\tvalue=True" in section(result, "PHASE")
    assert "example\tMISSING\tsame value\tvalue=1" in section(result, "PHASE")


@pytest.mark.spec("PROP-13")
def test_multiple_explicit_violations_survive_merging_and_skips(tmp_path):
    source = design(tmp_path, "TWO", "SKIP", "GROUP", "EXPECTED")
    test = tmp_path / "test_multiple.py"
    test.write_text('''
import pytest
from hypothesis import example, given, strategies as st
try:
    from builtins import ExceptionGroup
except ImportError:
    from exceptiongroup import ExceptionGroup

@pytest.mark.spec("TWO")
@pytest.mark.probe_example("first", n=100)
@pytest.mark.probe_example("second", n=101)
@example(n=102)
@given(n=st.just(99))
def test_two(n):
    assert n < 100

@pytest.mark.spec("SKIP")
@pytest.mark.probe_example("skipped", n=100)
@pytest.mark.probe_example("failed", n=101)
@given(n=st.just(99))
def test_then_skip(n):
    if n == 100:
        pytest.skip("offline")
    assert n < 100

@pytest.mark.spec("GROUP")
@pytest.mark.probe_example("group", n=100)
@given(n=st.just(99))
def test_incomplete(n):
    try:
        assert n < 100
    except AssertionError as failure:
        raise ExceptionGroup("refund", [failure, RuntimeError("offline")])

@pytest.mark.spec("EXPECTED")
@example(n=100).xfail()
@given(n=st.just(99))
def test_expected(n):
    assert n < 100
''')
    live = run(tmp_path, "verify", "--design", source, "--tests", test, code=1)
    assert run(tmp_path, "coverage", "--design", source, code=1, isolated=True) == live
    assert live.startswith("Coverage: 1/4\nReach: 4/4\n")
    assert "PASS\tEXPECTED\t" in live and "counterexample" not in section(live, "EXPECTED")
    assert "FAIL\tTWO\t" in live and "FAIL\tSKIP\t" in live
    two = section(live, "TWO")
    for label, n in [("first", 100), ("second", 101)]:
        assert f"example\tFAIL\t{label}\tn={n}" in two
        assert two.count(f"counterexample\tn={n}\n") == 1
    assert two.count("counterexample\tn=102\n") == 1
    assert "FAIL\tGROUP\t" in live
    group = section(live, "GROUP")
    assert "example\tFAIL\tgroup\tn=100" in group
    assert "error\tpytest.xml test_multiple.py::test_incomplete [incomplete]" in group
    skipped = section(live, "SKIP")
    assert "example\tFAIL\tfailed\tn=101" in skipped
    assert "example\tMISSING\tskipped\tn=100" in skipped
    assert "counterexample\tn=101" in skipped and " [incomplete]" in skipped


@pytest.mark.spec("PROP-14")
def test_invalid_example_declarations_do_not_publish(tmp_path):
    source = design(tmp_path, "LIMIT")
    test = tmp_path / "test_invalid.py"
    test.write_text('import pytest\n@pytest.mark.spec("LIMIT")\ndef test_old(): assert len([0]) == 1\n')
    args = ["verify", "--design", source, "--tests", test]
    run(tmp_path, *args)
    pointer = tmp_path / ".ai/qualityprobe/evidence.tsv"
    old = pointer.read_bytes()
    for marker, given in [
        ('("at", n=100)', False),
        ('("at", typo=100)', True),
        ('("", n=100)', True),
        ('("at", n=object())', True),
        ('("at", n=float("inf"))', True),
        ('("at", n="x" * 16384)', True),
        ('("at", n=99)\n@pytest.mark.probe_example("at", n=100)', True),
    ]:
        test.write_text(f'''from pathlib import Path
import pytest
from hypothesis import given, strategies as st

@pytest.mark.spec("LIMIT")
@pytest.mark.probe_example{marker}
{"@given(n=st.just(101))" if given else ""}
def test_invalid({"n" if given else ""}):
    Path("executed").touch()
    assert len([0]) == 1
''')
        err = run(tmp_path, *args, code=2)
        assert "test_invalid.py::test_invalid" in err and "probe_example" in err
        assert old == pointer.read_bytes() and "Run evidence:" not in err
        assert not (tmp_path / "executed").exists()
