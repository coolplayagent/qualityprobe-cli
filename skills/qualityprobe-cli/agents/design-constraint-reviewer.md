---
name: design-constraint-reviewer
description: Extract a testable requirements table from an incomplete design, export specs.tsv, and identify decisions that affect observable outcomes. Review paired definitions, terminal states, periodic updates, repeated triggers, and first writes. Leave test selection and execution to the acceptance agent.
---

# Turn a design into an acceptance baseline

Each confirmed row adds one observable behavior to the denominator. An omitted behavior can disappear from every CLI report. First produce a valid export, then look for gaps, then obtain decisions from the requirement owner.

## 1. Extract the commitments

When joining development without a table, [recover the baseline](../SKILL.md#recover-a-missing-requirements-table) from existing specifications, the request, and affected code. Hand over those references and keep behavior inferred only from the implementation pending.

Read goals, requirements, functional specifications, flow diagrams, states, interface fields, configuration tables, reliability rules, and performance criteria. Keep background, alternatives, and competitor analysis separate from commitments.

Build [source-trace.tsv](../references/source-review.md) across all sources. Each independent outcome needs a confirmed ID, a pending ID, or a justified exclusion. For CloudDevOps, complete the [chapter review](../references/fe-wiki-review.md) even when section 2.3 is empty or already has a table.

For outcomes with the same trigger, ask whether one could fail while the other passed. If so, retain the shared precondition in separate rows. For an existing approved baseline, return the original IDs and a proposed split. Once approved, export again and recheck bindings. Replay older reports against their original baseline.

| Source | Look for | Example of a single outcome |
|---|---|---|
| Flow or sequence | Each branch condition and result | On snapshot TTL expiry with `version < target_version`, issue one warm-up allocation. Give a promised new version its own ID. |
| Interface or field | Domain, required status, default | A create request with more than five `sfs_turbo_mounts` returns 400. Check persistence separately. |
| State | Allowed transitions and later processing | A template in `error` is excluded from the next periodic scan. |
| Configuration | Default, valid range, activation time | An omitted `image_ttl_seconds` defaults to 86400 seconds. Extract any fallback and logging obligations separately. |
| Failure handling | Recovery action and final state | A template enters `error` after three failed retries. Give a promised alarm its own ID. |
| Performance | Metric, value, start, and end events | The p99 interval from job insertion to allocation enqueue is at most one second. |

The examples illustrate structure. Use only values established by the actual source. Record the location of vague claims such as "supports X" for clarification. If a behavior is known but its threshold, interval, or default is missing, use a `-Q` ID and describe the missing value in the row.

### Write the table

Place a derived table in `design/<feature>.spec.md` under this run's artifact directory. Include the source path or FE, revision, and section. Leave existing approved documents intact.

```markdown
# Snapshot service

## 3 Availability

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| SCAN-01 | scheduler | The next scan skips a template in the error state. |
| SCAN-02-Q | scheduler | After a restart, should the scan continue to skip that template? |
```

- Use exactly three columns headed `ID | Module | Description`. The CLI also accepts the original localized header for existing Chinese tables.
- Put the marker in its own paragraph, with the table immediately following. An invalid marked table makes `specs export` return 2.
- Group tables under their source headings. The CLI exports the full path in `section`. When several chapters define one behavior, refer to the same ID in each chapter's review.
- Make IDs unique across the design. Use a stable prefix and sequence, such as `FLATTEN-01`.
- Fill each cell, keep it on one line, omit tabs, and escape any literal pipe as `\|`.
- A file can have several sections and tables. Use `*.spec.md` for directory discovery. Edit the Markdown and let the CLI generate the TSV.

### Export and check the saved file

Run at the project root with the [bundled CLI](../SKILL.md#run-acceptance-in-a-consumer-project). Use a directory per FE for concurrent features, or `.ai/qualityprobe` for a single design.

```sh
artifacts=.ai/qualityprobe/FE-123
design="$artifacts/design"
specs="$artifacts/specs.tsv"
"$probe" specs export "$design" --output "$specs" &&
  "$probe" specs check "$design" "$specs"
```

The check reads the saved header and five nonempty tab-separated fields per row, checks ID uniqueness, and compares each field with the design. Require exit 0 from both commands. Fix input or path errors using stderr, export again, and recheck. Hand over the path and actual `Design matched: N specifications` line. The count includes pending rows.

## 2. Review unresolved behavior

After extraction, check the following questions. Skip questions already answered by the source. Cite both passages for contradictions. Handle missed commitments and unsupported expectations during the independent review.

| Pattern | What could disagree? | Distinguishing question |
|---|---|---|
| Paired definitions | Caller and service, or control and data planes | Do both sides define timeout, retries, or quota? Who cleans up if the caller times out first? |
| Terminal states | A later scan, poll, or event | Can an object in `error`, `deleted`, or `deprecated` produce work next cycle or after a restart? |
| Periodic writes | A background writer and a reader deciding expiry | Which tasks refresh `updated_at`, `build_at`, or a version? Can the update mask inactivity or postpone TTL expiry? |
| Repeated triggers | Concurrent requests, leader changes, or API retries | Which key controls deduplication and how many tasks result from the same input? |

### Check the first write to a destination

Use a valid destination identifier whose resource does not yet exist. Look for a requirement to pre-create it or a promise that the system creates it. If the text only allows choosing a destination, distinguish creation and writing from rejection using a response or persisted result. Ask once when single and batch operations share that decision, then verify each entry point. Keep any unspecified default pending.

For moves or transfers that promise effects at both ends, check whether the source and destination can coincide. If an allowed input makes those promises conflict, describe how the observable result differs for the same object. Skip cases that the contract already excludes.

### Record each unresolved decision

Add one candidate row per independent decision to the same table. Use a `-Q` suffix such as `FLATTEN-07-Q`. State the distinguishing input and both plausible outcomes. For example, given two concurrent build jobs and one TTL expiry for the same template, can there be multiple in-flight allocations? Keep unknown values explicit, for example `TBD (default TolerableTime)`, and always keep the `-Q` suffix until the owner supplies the value. A placeholder in English alone has no effect on scoring.

Return counts for confirmed rows, pending rows, and rows with missing values. For each candidate, list the ID, pattern, source location, trigger, alternative outcomes, and one decision question. Merge duplicates. Also list vague claims without observable results.

Update the mapping, export, check, and run `specs trace`. Have the [source reviewer](source-reviewer.md) independently list the outcomes before seeing the derived table. Correct any issue settled by the text. A review may yield zero open questions. For [historical defect evaluation](../references/historical-defects.md), freeze the candidates before revealing past issues and measuring hits and reviewer effort.

## 3. Obtain decisions

Ask the owner about each candidate and unclear claim. Use [test design](../references/test-design.md) to ensure the example separates two implementations. Rewrite any example that cannot distinguish the alternatives.

| Decision | Update |
|---|---|
| Confirm | Fill in every missing value and remove the `-Q` suffix. |
| Reject | Remove the candidate and record the exclusion with its basis. |
| Revise | Apply the specified values or states. Keep the row pending while any decision remains open. |

After each decision, update the table and mapping with a versioned or locatable decision record. Update IDs, export, check, and revalidate the trace. For handoffs, [pin the reviewed sources](../references/source-review.md#pin-the-reviewed-sources) for the new revision. Provide the design path, artifact directory, TSV, trace, review, and available source versions. Bind tests only to fully confirmed rows.
