"""Convert a completed go test -json run (GOCONVEY_REPORTER=json) to JUnit."""
import argparse
import json
import re
from pathlib import Path
from xml.etree import ElementTree as ET

from bind_junit import add_property, add_receipt, checked_plan, publish


OPEN = ">->->OPEN-JSON->->->"
CLOSE = "<-<-<-CLOSE-JSON<-<-<"
ANSI = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
TERMINAL = {"pass", "skip", "fail"}


def convey_cases(test, output):
    """Read GoConvey's framed, comma-terminated sequence of scope objects."""
    frame = None
    for line in output.splitlines():
        if line.strip() == OPEN and frame is None:
            frame = []
        elif line.strip() == CLOSE and frame is not None:
            body = "\n".join(frame).strip()
            scopes = json.loads("[" + body.removesuffix(",") + "]")
            if not scopes:
                raise ValueError(f"{test}: empty GoConvey frame")
            path = []
            for index, scope in enumerate(scopes):
                depth = scope["Depth"]
                if not 1 <= depth <= len(path) + 1 or not scope["Title"].strip():
                    raise ValueError(f"{test}: invalid scope depth or title")
                path[depth - 1:] = [scope["Title"]]
                assertions = scope["Assertions"]
                if not assertions and index + 1 < len(scopes) and scopes[index + 1]["Depth"] > depth:
                    continue  # structural container only
                name = "/".join([test, *path])
                outcome = "pass" if assertions else "skipped"
                message = ""
                for assertion in assertions:
                    if assertion["Error"] is not None:
                        outcome, message = "error", str(assertion["Error"])
                        break
                    if assertion["Failure"]:
                        outcome, message = "failure", assertion["Failure"]
                    elif assertion["Skipped"] and outcome == "pass":
                        outcome = "skipped"
                yield name, outcome, message
            frame = None
        elif line.strip() in {OPEN, CLOSE}:
            raise ValueError(f"{test}: invalid GoConvey frame boundary")
        elif frame is not None:
            frame.append(line)
    if frame is not None:
        raise ValueError(f"{test}: truncated GoConvey frame")


def results(lines):
    active = {}
    packages = set()
    failed = set()
    cases = {}
    for line in lines:
        event = json.loads(line)
        action = event["Action"]
        if action == "build-fail":
            raise ValueError(f"Go build failed: {event.get('ImportPath')}")
        if action == "build-output":
            continue
        package, test = event["Package"], event.get("Test")
        key = (package, test)
        if test is None:
            if action == "start":
                packages.add(package)
            elif action in TERMINAL:
                if package not in packages or ((action == "fail") != (package in failed)):
                    raise ValueError(f"{package}: incomplete or unexplained package result {action}")
                packages.remove(package)
            continue
        if package not in packages:
            raise ValueError(f"{key}: missing package start")
        if action == "run" and key not in active:
            active[key] = []
        elif action == "output":
            active[key].append(event["Output"])
        elif action in TERMINAL:
            output = ANSI.sub("", "".join(active.pop(key)))
            blocks = list(convey_cases(test, output))
            if blocks:
                bad = any(status in {"failure", "error"} for _, status, _ in blocks)
                if (action == "fail") != bad or action == "skip":
                    raise ValueError(f"{key}: Go and GoConvey outcomes disagree")
            else:
                status = {"pass": "pass", "fail": "failure", "skip": "skipped"}[action]
                if action == "fail" and re.search(r"^(panic:|fatal error:)", output, re.MULTILINE):
                    status = "error"
                blocks = [(test, status, output if action == "fail" else "")]
            for name, status, message in blocks:
                if (package, name) in cases:
                    raise ValueError(f"{package}::{name}: duplicate case")
                cases[package, name] = status, message
            if action == "fail":
                failed.add(package)
        elif action not in {"pause", "cont"}:
            raise ValueError(f"{key}: unexpected test action {action}")
    if active or packages or not cases:
        raise ValueError(f"incomplete go test run: unfinished tests {list(active)}, packages {packages}")
    return cases


def convert(events, plan, revision):
    cases = results(events)
    expected = checked_plan(plan, cases)
    suite = ET.Element("testsuite", name="go test", tests=str(len(expected)))
    add_receipt(suite, revision, len(expected))
    for (package, name), ids in expected.items():
        case = ET.SubElement(suite, "testcase", classname=package, name=name)
        for spec in ids:
            add_property(case, "spec_id", spec)
        outcome, detail = cases[package, name]
        if outcome != "pass":
            detail = ANSI.sub("", detail)  # escapes inside the reporter JSON are decoded later
            ET.SubElement(case, outcome).text = re.sub(r"[\x00-\x08\x0b\x0c\x0e-\x1f]", "\ufffd", detail)
    return ET.ElementTree(suite)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("events", type=Path)
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    try:
        with args.events.open(encoding="utf-8") as stream:
            report = convert(stream, args.plan.read_text(encoding="utf-8"), args.revision)
        publish(report, args.out)
    except (OSError, ValueError, KeyError, TypeError, ET.ParseError) as exc:
        parser.exit(2, f"go-test conversion: {exc}\n")
