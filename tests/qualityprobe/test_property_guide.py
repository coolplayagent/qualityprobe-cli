"""Run the shipped refund properties against single faults and valid alternatives."""
import re
import shutil

import pytest

from test_acceptance import invoke, run, skill_reference


ALTERNATIVE = '''
class Refunds:
    def __init__(self):
        self.entries = []

    def submit(self, key, amount):
        if amount < 100:
            if not any(entry[0] == key for entry in self.entries):
                self.entries.append((key, amount))
            return "accepted"
        return "rejected"

    def total(self):
        return sum(value for _, value in self.entries)
'''


def verify_example(root, module, failures):
    example = skill_reference("property-example")
    work = root / ".ai/qualityprobe"
    (work / "tests").mkdir(parents=True)
    source = shutil.copy(example / "refund.spec.md", work)
    shutil.copy(example / "properties.py", work / "tests/test_refunds.py")
    (work / "refund.py").write_text(module, encoding="utf-8")
    run(root, "specs", "export", source, "--output", work / "specs.tsv")
    run(root, "specs", "check", source, work / "specs.tsv")
    code = int(bool(failures))
    live = invoke(root, "verify", "--design", source, "--revision", "example", code=code)
    archive = work / re.search(r"^Run evidence: (.+)$", live.stderr, re.M)[1]
    result = live.stdout
    assert run(root, "coverage", "--design", source, "--evidence", archive,
               code=code, isolated=True) == result
    assert result.startswith(f"Coverage: {4-len(failures)}/4\nReach: 4/4\n")
    assert set(re.findall(r"^FAIL\t(\S+)\t", result, re.M)) == failures
    return result


def reference(name="after.py"):
    return (skill_reference("property-example") / name).read_text(encoding="utf-8")


@pytest.mark.spec("PROP-07")
def test_packaged_boundary_exposes_all_three_mismatches(tmp_path):
    result = verify_example(tmp_path, reference("before.py"),
                            {"REF-LIMIT", "REF-REPLY", "REF-TOTAL"})
    assert "example\tFAIL\tat limit\tamount=100" in result
    assert "expected=rejected actual=accepted" in result
    assert "counterexample\tevents=[('a', 1), ('a', 1)]" in result
    assert "step=2 key=a expected=1 actual=2" in result
    assert "PASS\tREF-ALLOW\t" in result


@pytest.mark.spec("PROP-07")
def test_only_the_equality_boundary_is_wrong(tmp_path):
    broken = reference().replace("amount >= 100", "amount > 100")
    result = verify_example(tmp_path, broken, {"REF-LIMIT"})
    assert "example\tFAIL\tat limit\tamount=100" in result
    assert result.count("  counterexample\t") == 1


@pytest.mark.spec("PROP-07")
def test_all_rejections_do_not_pass_as_a_safe_limit(tmp_path):
    result = verify_example(tmp_path, reference().replace("amount >= 100", "True"),
                            {"REF-ALLOW", "REF-REPLY", "REF-TOTAL"})
    assert "expected=accepted actual=rejected" in result
    assert "PASS\tREF-LIMIT\t" in result


@pytest.mark.spec("PROP-09")
def test_retry_response_can_fail_without_double_posting(tmp_path):
    broken = reference().replace("self.posts.setdefault", 'if key in self.posts: return "duplicate"\n'
                                 "        self.posts.setdefault")
    result = verify_example(tmp_path, broken, {"REF-REPLY"})
    assert "expected=accepted actual=duplicate" in result
    assert "PASS\tREF-TOTAL\t" in result


@pytest.mark.spec("PROP-10")
def test_double_posting_can_fail_with_the_correct_response(tmp_path):
    broken = reference().replace("self.posts.setdefault(key, amount)",
                                 "self.posts[key] = self.posts.get(key, 0) + amount")
    result = verify_example(tmp_path, broken, {"REF-TOTAL"})
    assert "expected=1 actual=2" in result
    assert "step=3 key=a expected=80 actual=120" in result
    assert "PASS\tREF-REPLY\t" in result


@pytest.mark.spec("PROP-11")
def test_deduplicating_by_amount_loses_a_valid_request(tmp_path):
    broken = reference().replace("self.posts.setdefault(key, amount)",
                                 "self.posts.setdefault(amount, amount)")
    result = verify_example(tmp_path, broken, {"REF-TOTAL"})
    assert "step=2 key=b expected=80 actual=40" in result
    assert "PASS\tREF-REPLY\t" in result


@pytest.mark.spec("PROP-11")
@pytest.mark.parametrize("alternative", [False, True], ids=["reference", "alternative"])
def test_distinct_keys_survive_in_both_implementations(tmp_path, alternative):
    result = verify_example(tmp_path, ALTERNATIVE if alternative else reference(), set())
    assert "PASS\tREF-TOTAL\t" in result and "example\tPASS\tat limit\tamount=100" in result
    assert result.count("  property\t") == 4
