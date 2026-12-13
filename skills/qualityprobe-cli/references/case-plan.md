# Required case plans

If only the valid refund still runs, its pass can hide the loss of the over-limit test. Define which cases must appear before using filters, shards, renames, regression suites, or multiple critical boundaries. Check `capabilities --format json` for `cases.plan.v1`.

## Agree on scope before execution

1. For each confirmed requirement, identify critical inputs, observable outcomes, and a counterexample. A reviewed, complete prior batch can supply an initial inventory. Export to a new file and preserve the approved plan.
2. Compare the proposed rows with the change and test directory. Add new obligations, failure paths, and previous omissions. For a rename, check that the business assertion survives. Record the reason for any retired or replaced obligation. Keep failed, unavailable, and unexecuted cases in scope.
3. Save the approved `case-plan.tsv` with its source revision in the current artifact directory. If it covers a subset, identify the exclusions. Without a prior batch, build the table directly from the design and collected cases. A first run can supply a candidate for later review. Disclose the lack of an independent scope check for that run.

```sh
"$probe" cases export "$previous_run/evidence.tsv" --output "$artifacts/proposed.tsv"
```

Export validates the archive and includes passes, failures, skips, errors, and missing obligations from the previous plan. An archive without bindings yields exit 2. Use four UTF-8, tab-separated columns. Keep the two consecutive tabs for an empty pytest classname.

```tsv
spec_id	runner	classname	name
REFUND-02	pytest		.ai/qualityprobe/tests/test_refund.py::test_amount[over]
REFUND-02	junit	ledger.RefundTest	accepts_partial
```

Use the full pytest node ID collected from a consistent project root, with stable semantic parameter IDs. For JUnit, preserve the original classname and name in separate fields, leaving an absent classname empty. Keep spaces. Avoid control characters. Use confirmed IDs and unique rows.

Report order, filenames, and shard numbers play no part in identity. The same binding in two reports satisfies one obligation. Both results still count. When each platform must pass, use separate artifact directories or include the platform in the case identity. For [shared native results](native-junit.md), add one row per ID and choose the corresponding binding mode.

## Verify and replay

Export and check the design first. Add the approved plan to verification and inspection. Omit `--junit` for pytest alone. Inspect the exit status before continuing. Invalid plans exit 2 before tests start and leave the previous index in place. Stop on errors. Replay both 0 and 1 outcomes.

```sh
plan="$artifacts/case-plan.tsv"
"$probe" verify --design "$design" --artifacts "$artifacts" --revision "$build_id" \
  --case-plan "$plan" --junit "$report"
```

With `verify.run-evidence.v1`, set `relative` to the value printed after `Run evidence: ` on stderr. Use the fixed index for all later steps. A later run can replace the top-level pointer.

```sh
evidence="$artifacts/$relative"
"$probe" coverage --design "$design" --evidence "$evidence"
"$probe" inspect "$before_design" "$design" --revision "$build_id" \
  --evidence "$evidence" --case-plan "$plan"
```

On older CLIs, read the directory from the first field of line two of the top-level index only if you have exclusive access. Set `evidence` to `$artifacts/<run-directory>/evidence.tsv`. If attribution is uncertain, report the gap. Without `coverage.evidence.v1`, pass that batch's `specs.tsv` and `evidence.tsv` as positional arguments to `coverage` with `--design`. Avoid combining `--evidence` with `--artifacts`.

- For `CASE_PLAN_MISMATCH`, check the approved plan revision and selected batch. A batch without a plan cannot demonstrate compliance with a later one. Keep the archive and repeat the full scope when necessary.
- `Required bindings present` counts received bindings over planned bindings. Skips and execution errors count as received but prevent a pass. Name every `absent` ID and case. Check filters, shards, parameters, deletions, and changed bindings. Reverify all required cases for the same build together.
- An absence affects only its specification. Another pass can establish reach while the status remains `MISSING`. A business failure takes precedence as `FAIL`. Additional cases still count. The archived plan is sufficient for offline replay.
- A matching name cannot detect a deleted assertion inside the case. Use [before and after comparisons](historical-defects.md) for critical behavior and check that another valid implementation passes too.
