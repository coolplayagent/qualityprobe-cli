"""Compare local CLI builds on identical synthetic workloads. Requires Linux and GNU time."""
import argparse
import hashlib
import json
import platform
import statistics
import subprocess
import tempfile
import time
from pathlib import Path


HEADER = "# Product\n\n<!-- qualityprobe:requirements -->\n\n| ID | Module | Description |\n|---|---|---|\n"


def prepare(root, size, shards, payload, cases):
    design = root / "contract.spec.md"
    design.write_text(HEADER + "".join(f"| R{i} | ledger | Return amount {i} |\n" for i in range(size)),
                      encoding="utf-8")
    (root / "previous").mkdir()
    (root / "previous" / design.name).write_text(
        design.read_text(encoding="utf-8").replace("Return amount 0", "Return zero"), encoding="utf-8")
    first_line = len(HEADER.splitlines()) + 1
    rows = (f"contract.spec.md\tL{i+first_line}\tReturn amount {i}\tconfirmed\tR{i}\n" for i in range(size))
    (root / "trace.tsv").write_text("source\tanchor\tquote\tdisposition\ttarget\n" + "".join(rows),
                                    encoding="utf-8")
    # Real wiki exports can contain a long sequence of empty ATX headings.
    (root / "wiki.md").write_text("# Wiki\n" + "###\n\n" * size + HEADER + "| W | m | result |\n",
                                  encoding="utf-8")
    reports = []
    for shard in range(shards):
        group = range(shard, cases, shards)
        path = root / f"shard-{shard}.xml"
        with path.open("w", encoding="utf-8") as stream:
            stream.write(f'<testsuite tests="{len(group)}"><properties>'
                         '<property name="qualityprobe.revision" value="bench"/>'
                         f'<property name="qualityprobe.collected" value="{len(group)}"/></properties>')
            for i in group:
                stream.write(f'<testcase classname="account" name="check-{i}"><properties>'
                             f'<property name="spec_id" value="R{i % size}"/></properties></testcase>')
            stream.write("<system-out>" + "x" * payload + "</system-out></testsuite>")
        reports.extend(["--junit", path.name])
    return reports


def prepare_review(root, size):
    with (root / "ledger.py").open("w", encoding="utf-8") as code, \
         (root / "implementation.tsv").open("w", encoding="utf-8") as inventory, \
         (root / "mapping.tsv").open("w", encoding="utf-8") as mapping:
        inventory.write("revision\tbehavior_id\tsource\tanchor\tquote\tobservation\n")
        mapping.write("revision\tbehavior_id\tdisposition\ttarget\n")
        for i in range(size):
            code.write(f"def amount_{i}(): return {i}\n")
            inventory.write(f"bench\tB{i}\tledger.py\tL{i+1}\treturn {i}\tReturns {i}\n")
            mapping.write(f"bench\tB{i}\taligned\tR{i}\n")


def measure(root, binary, args):
    out = root / "output"
    stats = root / "rss"
    with out.open("wb") as stdout, (root / "diagnostic").open("wb") as stderr:
        start = time.perf_counter_ns()
        proc = subprocess.run(["/usr/bin/time", "-f", "%M", "-o", stats, binary, *args],
                              cwd=root, stdout=stdout, stderr=stderr)
        ms = (time.perf_counter_ns() - start) / 1e6
    if proc.returncode:
        raise RuntimeError((binary, args, proc.returncode, (root / "diagnostic").read_text()[-1000:]))
    return ms, int(stats.read_text()), out.read_bytes()


def benchmark(options, root):
    size = options.specs
    cases = options.cases_per_spec * size
    reports = prepare(root, size, options.shards, options.payload_kib * 1024, cases)
    design = "contract.spec.md"
    selector = ["--design", design]
    export = ["specs", "export", design]
    commands = {
        "export": export,
        "empty_headings": ["specs", "export", "wiki.md"],
        "trace": ["specs", "trace", design, ".", "trace.tsv"],
        "verify": ["verify", *selector, "--revision", "bench", *reports],
        "coverage": ["coverage", *selector],
        "inspect": ["inspect", design, design, "--revision", "bench"],
        "inspect_diff": ["inspect", f"previous/{design}", design, "--revision", "bench"],
    }
    if options.pytest:
        (root / "small.md").write_text(HEADER + "| W | m | result |\n", encoding="utf-8")
        (root / "test_one.py").write_text('import pytest\n@pytest.mark.spec("W")\n'
                                         'def test_one(): assert len("probe") == 5\n')
        commands["pytest"] = ["verify", "--design", "small.md", "--artifacts", "small",
                              "--tests", "test_one.py"]
    binaries = [path.resolve(strict=True) for path in options.binaries]
    for design_path, target in [(design, ".ai/qualityprobe"), ("small.md", "small")]:
        if (root / design_path).exists():
            measure(root, binaries[0], ["specs", "export", design_path, "--output", f"{target}/specs.tsv"])
    if len(set(binaries)) != len(binaries):
        raise ValueError("builds must be different paths")
    by_build = {binary: commands.copy() for binary in binaries}
    if options.implementation:
        prepare_review(root, size)
        by_build[binaries[-1]]["inspect_implementation"] = [
            *commands["inspect_diff"], "--implementation", "implementation.tsv", "--mapping", "mapping.tsv"]
    plan = b""
    if options.guarded:
        # Only the last binary needs the new capabilities. Construct required
        # identities independently, before executing any of the measured runs.
        plan = ("spec_id\trunner\tclassname\tname\n" + "".join(sorted(
            f"R{i % size}\tjunit\taccount\tcheck-{i}\n" for i in range(cases)))).encode()
        (root / "plan.tsv").write_bytes(plan)
        measure(root, binaries[-1], [*commands["trace"], "--write-lock", "source-lock.tsv"])
        by_build[binaries[-1]].update({
            "trace_pinned": [*commands["trace"], "--check-lock", "source-lock.tsv"],
            "verify_planned": [*commands["verify"], "--case-plan", "plan.tsv"],
            "coverage_planned": commands["coverage"],
            "export_cases": ["cases", "export", ".ai/qualityprobe/evidence.tsv"],
            "inspect_planned": [*commands["inspect_diff"], "--case-plan", "plan.tsv"],
            "coverage_problems": [*commands["coverage"], "--problems-only"],
        })
    expected = {}
    sizes = {}
    samples = {str(path): {key: [] for key in suite} for path, suite in by_build.items()}
    prefix = f"Coverage: {size}/{size}\nReach: {size}/{size}\n".encode()
    # Warm each build once. Alternate order to reduce drift due to heating and page cache.
    for iteration in range(options.samples + 1):
        for binary in (binaries if iteration % 2 == 0 else reversed(binaries)):
            for name, args in by_build[binary].items():
                elapsed, rss, output = measure(root, binary, args)
                if name.startswith("inspect"):
                    output = b"".join(line for line in output.splitlines(keepends=True)
                                      if not line.startswith(b"Archive: "))
                if name.startswith(("verify", "coverage", "inspect")) and prefix not in output:
                    raise ValueError(f"{name}: unexpected coverage")
                if name in {"verify", "verify_planned"} and output.count(b"\nPASS\tR") != size:
                    raise ValueError("unexpected number of passed specifications")
                if name == "inspect_implementation":
                    counts = f"Implementation links: {size}/{size}\nMapped behaviors: {size}/{size}\n".encode()
                    if counts not in output or output.count(b"\nIMPLEMENTATION_ALIGNED\t") != size:
                        raise ValueError("incomplete implementation review")
                    if hashlib.sha256(output[output.index(prefix):]).hexdigest() != expected["verify"]:
                        raise ValueError("implementation review changed the runtime verdict")
                if name == "verify" and output.count(b"\n  pass\t") != cases:
                    raise ValueError("unexpected number of passed cases")
                if name.startswith("inspect_") and b"EXPECTATION_CHANGED\tR0\n" not in output:
                    raise ValueError("expected a changed specification")
                if name.endswith("_planned") or name == "coverage_problems":
                    if f"Required bindings present: {cases}/{cases}\n".encode() not in output:
                        raise ValueError(f"{name}: missing required bindings")
                if name == "coverage_problems" and b"PASS\t" in output:
                    raise ValueError("unexpected passing details")
                if name == "export_cases" and output != plan:
                    raise ValueError("exported identities differ from the independent plan")
                if name == "empty_headings":
                    warnings = (root / "diagnostic").read_bytes()
                    if warnings.count(b"warning:") != size:
                        raise ValueError("missing wiki warnings")
                    fingerprint = hashlib.sha256(warnings).hexdigest()
                    if expected.setdefault("warning_stderr", fingerprint) != fingerprint:
                        raise ValueError("warning text or line numbers differ between builds")
                sha = hashlib.sha256(output).hexdigest()
                replay = {"coverage": "verify", "coverage_planned": "verify_planned", "trace_pinned": "trace"}
                if expected.setdefault(name, sha) != sha or expected[replay.get(name, name)] != sha:
                    raise ValueError(f"{name}: output differs between runs or builds")
                sizes[name] = len(output)
                if iteration:
                    samples[str(binary)][name].append((round(elapsed, 3), rss))
    results = {}
    for binary, metrics in samples.items():
        results[binary] = {"sha256": hashlib.sha256(Path(binary).read_bytes()).hexdigest(), "commands": {
            key: {"median_ms": statistics.median(v[0] for v in values),
                  "max_rss_kib": max(v[1] for v in values), "output_bytes": sizes[key],
                  "samples_ms_kib": values}
            for key, values in metrics.items()}}
    return {"host": platform.platform(), "specs": size, "cases": cases, "shards": options.shards,
            "payload_kib_per_shard": options.payload_kib, "samples": options.samples,
            "normalized_sha256": expected, "builds": results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", nargs="+", type=Path)
    parser.add_argument("--specs", type=int, default=10000)
    parser.add_argument("--cases-per-spec", type=int, default=1)
    parser.add_argument("--implementation", action="store_true", help="measure code review on the last binary")
    parser.add_argument("--shards", type=int, default=10)
    parser.add_argument("--payload-kib", type=int, default=0)
    parser.add_argument("--samples", type=int, default=5)
    parser.add_argument("--pytest", action="store_true", help="also time one Python example")
    parser.add_argument("--guarded", action="store_true", help="measure extra guards on the last binary")
    args = parser.parse_args()
    if min(args.samples, args.specs, args.shards, args.cases_per_spec) < 1 or args.payload_kib < 0 or args.shards > args.specs:
        parser.error("expected positive samples and cases per spec, 1 <= shards <= specs and nonnegative payload")
    work = Path(".ai/qualityprobe/benchmarks")
    work.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=work) as directory:
        print(json.dumps(benchmark(args, Path(directory).resolve()), indent=2))


if __name__ == "__main__":
    main()
