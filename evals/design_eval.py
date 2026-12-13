"""Freeze a design review, reveal its reference items, and score a reviewed attempt."""

import argparse
import hashlib
import json
import math
import sys
from pathlib import Path


def dump(value):
    return json.dumps(value, ensure_ascii=False, indent=2, allow_nan=False)


def digest(value):
    data = json.dumps(value, ensure_ascii=False, sort_keys=True, allow_nan=False)
    return hashlib.sha256(data.encode("utf-8")).hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def nonempty(value):
    return isinstance(value, str) and bool(value.strip())


def read(path):
    def unique_object(pairs):
        obj = {}
        for name, value in pairs:
            require(name not in obj, f"{path}: duplicate JSON field: {name}")
            obj[name] = value
        return obj

    with open(path, encoding="utf-8") as stream:
        return json.load(stream, object_pairs_hook=unique_object)


def indexed(rows):
    require(isinstance(rows, list), "expected an array of rows")
    result = {}
    for row in rows:
        require(isinstance(row, dict) and nonempty(row.get("id")), "row needs an id")
        identifier = row["id"]
        require(identifier not in result, f"duplicate id: {identifier}")
        result[identifier] = row
    return result


def validate_items(rows, require_source):
    items = indexed(rows)
    for row in items.values():
        require(row.get("kind") in ("confirmed", "question"), f"invalid kind: {row['id']}")
        require(nonempty(row.get("text")), f"missing text: {row['id']}")
        if require_source:
            require(nonempty(row.get("source")), f"missing source: {row['id']}")
    return items


def text_digest(path):
    return hashlib.sha256(Path(path).read_text(encoding="utf-8").encode("utf-8")).hexdigest()


def freeze(args):
    rows = read(args.answers)["rows"]
    validate_items(rows, require_source=True)
    metadata = {"skill": args.skill, "model": args.model, "budget": args.budget}
    require(all(map(nonempty, metadata.values())), "skill, model, budget are required")
    payload = {**metadata, "input_sha256": text_digest(args.input),
               "prompt_sha256": text_digest(args.prompt), "rows": rows}
    document = dump({"sha256": digest(payload), "attempt": payload})
    with open(args.output, "x", encoding="utf-8") as stream:
        stream.write(document + "\n")


def load_attempt(frozen, key):
    attempt = frozen["attempt"]
    require(digest(attempt) == frozen["sha256"], "frozen answer checksum mismatch")
    require(attempt["input_sha256"] == key["input_sha256"], "wrong input for this key")
    require(key["suite"] in ("regression", "exploration"), "invalid suite")
    answers = validate_items(attempt["rows"], require_source=True)
    expected = validate_items(key["expected"], require_source=False)
    defects = indexed(key.get("defects", []))
    if defects or "origin" in key:
        require(key.get("origin") in ("synthetic", "historical"),
                "identify synthetic or historical case origin")
    for defect in defects.values():
        require(nonempty(defect.get("text")), "defect needs a trigger and observable consequence")
    return answers, expected, defects


def reveal(frozen, key):
    answers, expected, defects = load_attempt(frozen, key)
    return {
        "answer_sha256": frozen["sha256"], "key_sha256": digest(key),
        "reference": list(expected.values()), "known_defects": list(defects.values()),
        "reviewer": "", "minutes": None,
        "rows": [
            {"id": row["id"], "kind": row["kind"], "source": row["source"],
             "answer": row["text"], "verdict": "",
             "expected": [], "defects": [], "reason": ""}
            for row in answers.values()
        ]
    }


def score(frozen, key, review):
    answers, expected, defects = load_attempt(frozen, key)
    require(review["answer_sha256"] == frozen["sha256"] and review["key_sha256"] == digest(key),
            "review must refer to this frozen answer and key")
    require(indexed(review["reference"]) == expected and indexed(review["known_defects"]) == defects,
            "reviewed reference items differ from the frozen key")
    require(nonempty(review["reviewer"]), "reviewer is required")
    minutes = review["minutes"]
    require(minutes is None or (type(minutes) in (int, float)
                                and math.isfinite(minutes) and minutes >= 0),
            "human minutes must be null or a finite, non-negative number")
    decisions = indexed(review["rows"])
    require(answers.keys() == decisions.keys(), "review must cover every submitted row exactly once")
    covered = set()
    found_defects = set()
    metrics = dict.fromkeys(("confirmed_expected", "confirmed_hit", "confirmed_missed",
                            "question_expected", "question_hit", "question_missed",
                            "unsupported", "irrelevant", "duplicate", "pending",
                            "valid_extra", "merged_confirmed", "review_minutes"), 0)
    for identifier, decision in decisions.items():
        verdict = decision["verdict"]
        original = answers[identifier]
        kind = original["kind"]
        require(decision["kind"] == kind and decision["source"] == original["source"]
                and decision["answer"] == original["text"],
                f"reviewed row differs from the frozen answer: {identifier}")
        permitted = {"match", "duplicate", "valid_extra", "pending"}
        permitted.add("unsupported" if kind == "confirmed" else "irrelevant")
        require(verdict in permitted, f"invalid verdict for {identifier}: {verdict}")
        require(nonempty(decision.get("reason")), f"review reason required: {identifier}")
        hits = decision.get("defects", [])
        require(isinstance(hits, list) and all(isinstance(hit, str) and hit in defects for hit in hits),
                f"unknown defect: {identifier}")
        require(not hits or verdict in ("match", "valid_extra"), f"unsupported defect hit: {identifier}")
        found_defects.update(hits)
        matches = decision["expected"]
        require(isinstance(matches, list), f"expected must be an array: {identifier}")
        if verdict == "match":
            require(bool(matches), f"missing matched item: {identifier}")
            require(all(isinstance(item, str) and item in expected and expected[item]["kind"] == kind
                        for item in matches), f"wrong matched item: {identifier}")
            require(len(set(matches)) == len(matches), f"repeated match: {identifier}")
            if kind == "confirmed" and len(matches) > 1:
                metrics["merged_confirmed"] += 1
            covered.update(matches)
        else:
            require(not matches, f"only match verdicts can credit reference items: {identifier}")
            metrics[verdict] += 1
    missing = []
    for identifier, item in expected.items():
        kind = item["kind"]
        metrics[kind + "_expected"] += 1
        if identifier in covered:
            metrics[kind + "_hit"] += 1
        else:
            metrics[kind + "_missed"] += 1
            missing.append(identifier)
    metrics["review_minutes"] = minutes
    metrics["defects_expected"] = len(defects)
    metrics["defects_hit"] = len(found_defects)
    attempt = frozen["attempt"]
    return {
        **{k: attempt[k] for k in ("model", "budget", "skill", "input_sha256", "prompt_sha256")},
        "suite": key["suite"], "origin": key.get("origin"), "answer_sha256": frozen["sha256"],
        "key_sha256": digest(key), "defects_missed": sorted(defects.keys() - found_defects),
        "review_sha256": digest(review), "reviewer": review["reviewer"],
        "metrics": metrics, "missed": missing
    }


def compare(baseline, candidate):
    for field in ("suite", "origin", "model", "budget", "prompt_sha256", "input_sha256", "key_sha256"):
        require(baseline[field] == candidate[field], f"runs differ on {field}")
    before, after = baseline["metrics"], candidate["metrics"]
    require(before.keys() == after.keys(), "incompatible metrics")
    metrics = {}
    for key, value in before.items():
        next_value = after[key]
        delta = None if value is None or next_value is None else next_value - value
        metrics[key] = {"baseline": value, "candidate": next_value, "delta": delta}
    return {
        "baseline": baseline["skill"], "candidate": candidate["skill"], "suite": baseline["suite"],
        "origin": baseline["origin"], "input_sha256": baseline["input_sha256"], "metrics": metrics
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("freeze", help="write a new frozen answer, refusing overwrite")
    for field in ("input", "answers", "output"):
        create.add_argument(field)
    for field in ("skill", "model", "budget"):
        create.add_argument("--" + field, required=True)
    create.add_argument("--prompt", default=Path(__file__).with_name("task.md"))
    for name, fields in (("reveal", ("frozen", "key")), ("score", ("frozen", "key", "review")),
                         ("compare", ("baseline", "candidate"))):
        command = commands.add_parser(name)
        for field in fields:
            command.add_argument(field)
    args = parser.parse_args()
    try:
        if args.command == "freeze":
            freeze(args)
        elif args.command == "reveal":
            print(dump(reveal(read(args.frozen), read(args.key))))
        elif args.command == "score":
            print(dump(score(read(args.frozen), read(args.key), read(args.review))))
        else:
            print(dump(compare(read(args.baseline), read(args.candidate))))
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(2, f"{args.command}: {error}\n")


if __name__ == "__main__":
    main()
