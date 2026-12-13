"""Exercise interleaved publications and independent replay against one CLI."""
import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


# Each group contains one invalid input and four independently replayable verdicts.
SCENARIOS = (
    ("pass", "", "PASS", 0, 1),
    ("fail", "<failure/>", "FAIL", 1, 1),
    ("absent", "", "MISSING", 1, 1),
    ("error", "<error/>", "MISSING", 1, 0),
    ("obsolete", "", None, 2, None),
)


def exercise(command, root, repetitions, jobs):
    spec = "order.spec.md"
    revision = "same-build"
    work = Path(".ai/qualityprobe")
    (root / spec).write_text(
        "# Checkout\n\n<!-- qualityprobe:requirements -->\n\n"
        "| ID | Module | Description |\n|---|---|---|\n| A | order | One invoice. |\n",
        encoding="utf-8")

    def run(*args):
        result = subprocess.run([*command, *args], capture_output=True, text=True, cwd=root,
                                encoding="utf-8", timeout=90)
        return result.returncode, result.stdout, result.stderr

    code, _, error = run("specs", "export", spec, "--output", work / "specs.tsv")
    assert code == 0, error

    def write(i):
        name = f"case-{i}"
        scenario, tag, verdict, wanted, reached = SCENARIOS[i % len(SCENARIOS)]
        build = "obsolete" if scenario == "obsolete" else revision
        xml = f'{i}.xml'
        plan = f'{i}.tsv'
        (root / xml).write_text(
            '<testsuite tests="1"><properties>'
            f'<property name="qualityprobe.revision" value="{build}"/>'
            '<property name="qualityprobe.collected" value="1"/></properties>'
            f'<testcase classname="C" name="{name}"><properties>'
            f'<property name="spec_id" value="A"/></properties>{tag}</testcase></testsuite>',
            encoding="utf-8")
        header = 'spec_id\trunner\tclassname\tname\n'
        expected = f'A\tjunit\tC\t{name}\n'
        if scenario == "absent":
            expected += f'A\tjunit\tC\tmissing-{i}\n'
        (root / plan).write_text(header + expected, encoding="utf-8")
        result, report, diagnostic = run("verify", "--design", spec, "--revision", revision,
                                         "--junit", xml, "--case-plan", plan)
        assert result == wanted, (i, report, diagnostic)
        paths = re.findall(r"(?m)^Run evidence: (.+)$", diagnostic)
        if result == 2:
            assert not paths and not report and "revision" in diagnostic
            return None
        assert len(paths) == 1 and re.fullmatch(r"runs/run-[a-zA-Z0-9_-]+/evidence\.tsv", paths[0]), diagnostic
        assert f"{verdict}\tA\t" in report and f"C::{name}\n" in report, (i, report)
        assert f"Coverage: {int(verdict == 'PASS')}/1\nReach: {reached}/1\n" in report, (i, report)
        count = 2 if scenario == "absent" else 1
        assert f"Required bindings present: 1/{count}\n" in report, (i, report)
        assert ("  absent\t" in report) == (scenario == "absent"), (i, report)
        return (i, paths[0], result, report, header + expected)

    def read():
        code, report, err = run("coverage", "--design", spec)
        assert code in (0, 1), err
        return code, report

    def replay(row):
        i, path, status, expected, plan = row
        rc, replayed, err = run("coverage", "--design", spec, "--evidence", work / path)
        assert (rc, replayed) == (status, expected), (i, err)
        rc, actual, err = run("cases", "export", work / path)
        assert rc == 0 and actual == plan, (i, err)
        return {'case': i, 'index': path, 'status': status,
                'sha256': hashlib.sha256(replayed.encode()).hexdigest()}

    # Establish a valid pointer before any readers race with later publications.
    seed = write(0)
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        writers, readers = [], []
        for i in range(1, repetitions * len(SCENARIOS) + 1):
            writers.append(pool.submit(write, i))
            if i % 3 == 0:
                readers.append(pool.submit(read))
        complete = [seed] + [row for row in (f.result() for f in writers) if row is not None]
        assert len(complete) == repetitions * 4 + 1
        assert len({row[1] for row in complete}) == len(complete)
        assert len(list((root / work / 'runs').iterdir())) == len(complete)
        valid = {row[2:4] for row in complete}
        for job in readers:
            receipt = job.result()
            assert receipt in valid, receipt
        final = read()
        assert final in valid, final
        batches = list(pool.map(replay, complete))
    return {'workers': jobs, 'writes': 1 + len(writers), 'complete': len(batches),
            'invalid': len(writers) + 1 - len(batches), 'live_reads': len(readers) + 1,
            'replayed': len(batches), 'batches': batches}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--jobs', type=int, default=8, help='maximum concurrent CLI processes')
    parser.add_argument('--repeat', type=int, default=10, help='sets of five different outcomes')
    parser.add_argument('--keep', action='store_true', help='also retain the project on success')
    parser.add_argument('command', nargs='+', help='absolute CLI path or launcher and CLI path')
    options = parser.parse_args()
    if not __debug__:
        parser.error('run Python without -O to check the results')
    if options.jobs < 1 or options.repeat < 1:
        parser.error('--jobs and --repeat must be positive')
    out = Path('.ai/qualityprobe/publication-check')
    out.mkdir(exist_ok=True, parents=True)
    root = Path(tempfile.mkdtemp(dir=out)).resolve()
    try:
        result = exercise(options.command, root, options.repeat, options.jobs)
    except BaseException:
        print(f"Retained failed project: {root}", file=sys.stderr)
        raise
    if options.keep:
        print(f"Retained project: {root}", file=sys.stderr)
    else:
        shutil.rmtree(root)
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
