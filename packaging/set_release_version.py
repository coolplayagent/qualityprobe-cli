"""Set the source versions used to publish one qualityprobe-cli release."""

import argparse
from pathlib import Path
import re


ROOT = Path(__file__).resolve().parents[1]
VERSION = r"[0-9]+\.[0-9]+\.[0-9]+"
# Each prefix/suffix pair identifies one project-owned version. Cargo.lock also
# contains third-party package versions which must survive a release bump.
VERSION_FIELDS = {
    "Cargo.toml": (r'^\[package\]\nname = "qualityprobe-cli"\nversion = "', r'"$'),
    "Cargo.lock": (r'^name = "qualityprobe-cli"\nversion = "', r'"$'),
    "MODULE.bazel": (r'^module\(name = "qualityprobe_cli", version = "', r'"\)$'),
    "BUILD.bazel": (r'^    out = "qualityprobe-cli-v', r'\.tar\.gz",$'),
    "skills/qualityprobe-cli/SKILL.md": (r'^  version: "', r'"$'),
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag", help="release tag such as v0.6.0")
    parser.add_argument("--check", action="store_true", help="report mismatches without writing")
    args = parser.parse_args()
    if not re.fullmatch("v" + VERSION, args.tag):
        parser.error("expected a release tag in the form vX.Y.Z")

    version = args.tag[1:]
    edits = {}
    for name, (prefix, suffix) in VERSION_FIELDS.items():
        path = ROOT / name
        source = path.read_text(encoding="utf-8")
        matches = list(re.finditer(prefix + f"(?P<version>{VERSION})" + suffix, source, re.MULTILINE))
        if len(matches) != 1:
            parser.exit(1, f"{name}: expected exactly one project version\n")
        match = matches[0]
        if match["version"] != version:
            start, end = match.span("version")
            edits[path] = source[:start] + version + source[end:]

    if edits and args.check:
        stale = ", ".join(str(p.relative_to(ROOT)) for p in edits)
        parser.exit(1, f"{args.tag} does not match: {stale}\n")
    for path, source in edits.items():
        path.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
