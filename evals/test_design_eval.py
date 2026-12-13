import argparse
import copy
import json
import tempfile
import unittest
from pathlib import Path

import design_eval as ev


HERE = Path(__file__).parent


class DesignEvalTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        case = HERE / "cases" / "reconcile"
        self.key = ev.read(case / "key.json")
        rows = [
            {"id": "A1", "kind": "confirmed", "source": "次日同步",
             "text": "冲正造成新的金额不符时，在操作员界面能找到它。"},
            {"id": "A2", "kind": "question", "source": "次日同步",
             "text": "已结清记录碰上次日冲正，重开还是新增？"},
            {"id": "A3", "kind": "confirmed", "source": "当日同步",
             "text": "未复核的差异在半小时后自动结清。"}
        ]
        answers = root / "answers.json"
        answers.write_text(json.dumps({"rows": rows}), encoding="utf-8")
        self.args = argparse.Namespace(
            input=case / "input.md", prompt=HERE / "task.md", answers=answers,
            output=root / "frozen.json", model="test", budget="one pass", skill="fixture")
        ev.freeze(self.args)
        self.frozen = ev.read(self.args.output)

    def review(self):
        review = ev.reveal(self.frozen, self.key)
        review["reviewer"] = "agent/fixture"
        first, second, third = review["rows"]
        first.update(verdict="match", expected=["D3"], defects=["SYN-1"], reason="最终可见状态一致")
        second.update(verdict="match", expected=["D4"], reason="保留两种解释")
        third.update(verdict="unsupported", reason="原文没有自动结清承诺")
        return review

    def test_public_samples_are_bound_to_input(self):
        suites = set()
        for path in (HERE / "cases").glob("*/key.json"):
            key = ev.read(path)
            self.assertIn(key["origin"], {"synthetic", "historical"})
            self.assertEqual(key["input_sha256"], ev.text_digest(path.with_name("input.md")))
            ev.validate_items(key["expected"], require_source=False)
            suites.add(key["suite"])
        self.assertEqual(suites, {"exploration", "regression"})

    def test_scores_semantics_and_separate_denominators(self):
        result = ev.score(self.frozen, self.key, self.review())
        self.assertEqual(result["origin"], "synthetic")
        metrics = result["metrics"]
        self.assertEqual((metrics["confirmed_expected"], metrics["confirmed_hit"]), (3, 1))
        self.assertEqual((metrics["question_expected"], metrics["question_hit"]), (1, 1))
        self.assertEqual((metrics["defects_expected"], metrics["defects_hit"]), (1, 1))
        self.assertEqual(metrics["unsupported"], 1)
        self.assertEqual(result["missed"], ["D1", "D2"])
        self.assertIsNone(metrics["review_minutes"])

    def test_valid_new_question_can_hit_defect_without_claiming_source(self):
        review = self.review()
        review["rows"][0].update(defects=[])
        review["rows"][1].update(verdict="valid_extra", expected=[], defects=["SYN-1"])
        metrics = ev.score(self.frozen, self.key, review)["metrics"]
        self.assertEqual((metrics["question_hit"], metrics["defects_hit"], metrics["valid_extra"]),
                         (0, 1, 1))
        review["rows"][0].update(defects=["SYN-1"])
        self.assertEqual(ev.score(self.frozen, self.key, review)["metrics"]["defects_hit"], 1)

    def test_wrong_key_review_and_mutations_are_rejected(self):
        with self.assertRaises(FileExistsError):
            ev.freeze(self.args)
        with self.assertRaisesRegex(ValueError, "wrong input"):
            ev.reveal(self.frozen, ev.read(HERE / "cases" / "pickup" / "key.json"))
        review = self.review()
        for rows in (review["rows"][:-1], review["rows"] + [review["rows"][0]]):
            with self.assertRaises(ValueError):
                ev.score(self.frozen, self.key, dict(review, rows=rows))
        with self.assertRaisesRegex(ValueError, "refer to"):
            ev.score(self.frozen, self.key, dict(review, key_sha256="other"))
        with self.assertRaisesRegex(ValueError, "matched item"):
            review["rows"][1]["expected"] = ["D1"]
            ev.score(self.frozen, self.key, review)
        self.frozen["attempt"]["rows"][0]["text"] = "replaced"
        with self.assertRaisesRegex(ValueError, "checksum"):
            ev.score(self.frozen, self.key, review)

    def test_compare_rejects_changed_conditions_and_preserves_null(self):
        result = ev.score(self.frozen, self.key, self.review())
        with self.assertRaisesRegex(ValueError, "budget"):
            ev.compare(result, dict(result, budget="different"))
        newer = copy.deepcopy(result)
        newer["metrics"].update(confirmed_hit=3, review_minutes=2.5)
        delta = ev.compare(result, newer)["metrics"]
        self.assertEqual(delta["confirmed_hit"]["delta"], 2)
        self.assertIsNone(delta["review_minutes"]["delta"])

    def test_review_cannot_replace_the_material_that_was_judged(self):
        review = self.review()
        for field in ("kind", "source", "answer"):
            altered = copy.deepcopy(review)
            altered["rows"][0][field] = "different"
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "frozen answer"):
                ev.score(self.frozen, self.key, altered)
        for field in ("reference", "known_defects"):
            altered = copy.deepcopy(review)
            altered[field][0]["text"] = "different"
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "frozen key"):
                ev.score(self.frozen, self.key, altered)
        # Sorting the review for the domain reviewer preserves the identities.
        review["reference"].reverse()
        review["rows"].reverse()
        self.assertEqual(ev.score(self.frozen, self.key, review)["metrics"]["confirmed_hit"], 1)

    def test_duplicate_json_fields_do_not_silently_override_decisions(self):
        review = self.args.output.parent / "review.json"
        review.write_text('{"rows":[{"verdict":"unsupported","verdict":"match"}]}', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "duplicate JSON field: verdict"):
            ev.read(review)


if __name__ == "__main__":
    unittest.main()
