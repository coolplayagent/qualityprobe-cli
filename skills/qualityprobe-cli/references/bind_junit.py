"""Bind native JUnit reports to a pre-run TSV collection plan."""
import argparse
from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET


def add_property(element, key, value):
    properties = element.find("properties")
    if properties is None:
        properties = ET.Element("properties")
        element.insert(0, properties)
    ET.SubElement(properties, "property", name=key, value=value)


def checked_plan(plan, cases):
    expected = {}
    for line, row in enumerate(plan.splitlines(), 1):
        fields = row.split("\t")
        if len(fields) < 2 or not all(field.strip() for field in fields[1:]):
            raise ValueError(f"invalid plan row {line}: {row!r}")
        key = tuple(fields[:2])
        if key in expected:
            raise ValueError(f"duplicate plan row {line}: {key!r}")
        expected[key] = fields[2:]
    if expected.keys() != cases.keys():
        raise ValueError(f"missing cases: {sorted(expected.keys() - cases.keys())}; "
                         f"unexpected cases: {sorted(cases.keys() - expected.keys())}")
    return expected


def add_receipt(root, revision, collected):
    if not revision or revision.strip() != revision or not revision.isprintable():
        raise ValueError("expected a nonempty one-line revision")
    add_property(root, "qualityprobe.revision", revision)
    add_property(root, "qualityprobe.collected", str(collected))


def bind(root, plan, revision):
    cases = {}
    for case in root.iter("testcase"):
        key = (case.get("classname", ""), case.get("name"))
        if not key[1] or key in cases:
            raise ValueError(f"unnamed or duplicate testcase: {key!r}")
        cases[key] = case
    if not cases:
        raise ValueError("report contains no testcases")
    for prop in root.iter("property"):
        if prop.get("name") in {"spec_id", "qualityprobe.revision", "qualityprobe.collected"}:
            raise ValueError(f"report already contains binding or receipt {prop.get('name')!r}")
    expected = checked_plan(plan, cases)
    for key, ids in expected.items():
        for spec in ids:
            add_property(cases[key], "spec_id", spec)
    add_receipt(root, revision, len(expected))
    return ET.ElementTree(root)


def normalize_results(root):
    # GoogleTest reports disabled cases separately from run-time skips.
    for suite in root.iter():
        if suite.tag not in {"testsuite", "testsuites"} or "skipped" not in suite.attrib:
            continue
        suppressed = sum(case.get("result") == "suppressed" for case in suite.iter("testcase"))
        if suppressed:
            suite.set("skipped", str(int(suite.get("skipped")) + suppressed))
    for case in root.iter("testcase"):
        result = case.get("result")
        if result == "suppressed" and case.get("status") == "notrun":
            if any(case.find(tag) is not None for tag in ("failure", "error", "skipped")):
                raise ValueError(f"conflicting disabled testcase result: {case.get('name')}")
            ET.SubElement(case, "skipped", message="GoogleTest disabled")
        elif result == "skipped" and case.find("skipped") is None:
            raise ValueError(f"missing skipped result: {case.get('name')}")
        elif result not in {None, "skipped", "completed"}:
            raise ValueError(f"unrecognized testcase result {result!r}: {case.get('name')}")
        # GoogleTest and jest-junit may emit one failure per assertion.
        failures = case.findall("failure")
        if len(failures) > 1:
            failures[0].text = "\n".join(f.text or f.get("message", "") for f in failures)
            for extra in failures[1:]:
                case.remove(extra)


def read_reports(paths):
    combined = ET.Element("testsuites")
    for path in paths:
        root = ET.parse(path).getroot()
        if root.tag not in {"testsuite", "testsuites"}:
            raise ValueError(f"{path}: expected testsuite or testsuites")
        if root.tag == "testsuites" and root.find("testcase") is not None:
            raise ValueError(f"{path}: testcase outside testsuite")
        normalize_results(root)
        # Preserve each input's declared totals for the CLI to cross-check.
        root.tag = "testsuite"
        combined.append(root)
    return combined


def publish(report, destination):
    with TemporaryDirectory(dir=destination.parent) as staging:
        tmp = Path(staging) / "report.xml"
        report.write(tmp, encoding="utf-8", xml_declaration=True)
        ET.parse(tmp)  # Validate XML characters from the TSV and revision too.
        tmp.replace(destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reports", nargs="+", type=Path)
    parser.add_argument("--plan", required=True, type=Path)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    try:
        root = read_reports(args.reports)
        report = bind(root, args.plan.read_text(encoding="utf-8"), args.revision)
        publish(report, args.out)
    except (ValueError, OSError, ET.ParseError) as exc:
        parser.exit(2, f"JUnit binding: {exc}\n")
