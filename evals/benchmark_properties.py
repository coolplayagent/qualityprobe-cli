"""Compare two local CLI builds on reproducible Hypothesis runs (Linux, GNU time)."""
import argparse
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time
from importlib.metadata import version
from pathlib import Path

from benchmark_cli import HEADER


# Keep an independent record of *every* call, including shrink attempts and
# final replays. Timing is comparable only if the two builds do the same work.
PROPERTY = '''
import json
from pathlib import Path
import pytest
from hypothesis import Phase, given, seed, settings, strategies as st

calls = []

@pytest.fixture(scope="session", autouse=True)
def record():
    yield
    Path("calls.json").write_text(json.dumps(calls))

@pytest.mark.spec("LIMIT")
@seed(397)
@settings(database=None, deadline=None, max_examples={examples},
          phases=(Phase.generate, Phase.shrink))
@given(amount={strategy})
def test_cap(amount):
    calls.append([amount, 0])
    total = 0
    if isinstance(amount, list):
        for value in amount:
            total = min(total + value, {cap})
        calls[-1][1] += 1
        assert total == min(sum(amount), 99)
        return
    for step in range(1, {steps} + 1):
        total = min(total + amount, {cap})
        expected = min(step * amount, 99)
        calls[-1][1] += 1
        assert total == expected
'''


def execute(root, binary, args, code=0):
    stats = root / "rss"
    start = time.perf_counter_ns()
    result = subprocess.run(["/usr/bin/time", "-q", "-f", "%M %U %S", "-o", stats, binary, *args],
                            cwd=root, text=True, capture_output=True,
                            env=dict(os.environ, QUALITYPROBE_PYTHON=sys.executable, PYTHONHASHSEED="0"))
    ms = (time.perf_counter_ns() - start) / 1e6
    if result.returncode != code:
        raise RuntimeError((binary, args, result.returncode, result.stdout, result.stderr[-2000:]))
    rss, user, system = stats.read_text().split()
    return result, round(ms, 3), int(rss), round((float(user) + float(system)) * 1000)


def benchmark(root, builds, samples):
    design = "contract.spec.md"
    (root / design).write_text(HEADER + "| LIMIT | ledger | Cap posted totals at 99. |\n")
    execute(root, builds[0], ["specs", "export", design, "--output", ".ai/qualityprobe/specs.tsv"])
    test = root / "test_cap.py"
    results = {}
    amounts = "st.integers(min_value=1, max_value=100000)"
    batches = "st.lists(st.integers(1, 25), min_size=3, max_size=20)"
    for label, examples, steps, cap, strategy in [
        ("short", 50, 1, 99, amounts), ("lists", 400, 1, 99, batches),
        ("history", 300, 150, 99, amounts), ("shrink", 100, 1, 100, amounts),
    ]:
        test.write_text(PROPERTY.format(examples=examples, steps=steps, cap=cap, strategy=strategy))
        failed = cap != 99
        reference = None
        timings = [[], []]
        outputs = {}
        for trial in range(samples + 1):
            for index in ((1, 0) if trial % 2 else (0, 1)):
                binary = builds[index]
                calls = root / "calls.json"
                calls.unlink(missing_ok=True)
                live, duration, rss, cpu = execute(root, binary, [
                    "verify", "--design", design, "--tests", test.name, "--revision", "bench",
                ], int(failed))
                archive = Path(".ai/qualityprobe") / re.search(
                    r"^Run evidence: (.+)$", live.stderr, re.M)[1]
                replay, *_ = execute(root, binary, [
                    "coverage", "--design", design, "--evidence", archive,
                ], int(failed))
                history = json.loads(calls.read_bytes())
                passed = int(not failed)
                verdict = "FAIL" if failed else "PASS"
                if (live.stdout != replay.stdout
                        or not live.stdout.startswith(f"Coverage: {passed}/1\nReach: 1/1\n")
                        or f"\n{verdict}\tLIMIT\t" not in live.stdout
                        or f"  {verdict.lower()}\tpytest.xml test_cap.py::test_cap\n" not in live.stdout
                        or outputs.setdefault(index, live.stdout) != live.stdout):
                    raise ValueError(f"{label} verdict or replay changed: {live.stdout}")
                if (not failed and len(history) != examples) or any(n != steps for _, n in history):
                    raise ValueError(f"{label} did not run all expected comparisons")
                if failed and history[-1][0] != 100:
                    raise ValueError("unexpected final counterexample")
                if index == 1 and ("  property\t" not in live.stdout or
                                   (failed and "  counterexample\tamount=100\n" not in live.stdout) or
                                   (not failed and f"checked={examples}\tunchecked=0\n" not in live.stdout)):
                    raise ValueError("candidate lost property evidence")
                if reference is None:
                    reference = history
                if history != reference:
                    raise ValueError(f"{label} changed inputs or assertion counts")
                if trial:
                    timings[index].append((duration, rss, cpu))
        results[label] = {
            "calls": len(reference), "comparisons": sum(n for _, n in reference),
            "calls_sha256": hashlib.sha256(json.dumps(reference).encode()).hexdigest(),
            "builds": [
                {"median_ms": statistics.median(t for t, _, _ in rows),
                 "median_cpu_ms": statistics.median(cpu for _, _, cpu in rows),
                 "max_rss_kib": max(r for _, r, _ in rows), "samples_ms_kib_cpu_ms": rows}
                for rows in timings],
        }
    return {
        "host": platform.platform(), "python": platform.python_version(),
        "pytest": version("pytest"), "hypothesis": version("hypothesis"),
        "builds": [{"path": str(p), "sha256": hashlib.sha256(p.read_bytes()).hexdigest()}
                   for p in builds],
        "samples": samples, "results": results,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--samples", type=int, default=5)
    args = parser.parse_args()
    builds = [p.resolve(strict=True) for p in (args.baseline, args.candidate)]
    if args.samples < 1 or builds[0] == builds[1]:
        parser.error("provide different builds and a positive sample count")
    work = Path(".ai/qualityprobe/benchmarks")
    work.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=work) as directory:
        print(json.dumps(benchmark(Path(directory).resolve(), builds, args.samples), indent=2))


if __name__ == "__main__":
    main()
