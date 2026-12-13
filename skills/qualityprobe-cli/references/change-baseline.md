# Recover a requirements table for an export fix

Suppose the only existing design is the "Empty results" section of `docs/export.md`. It requires a header for an empty list. Ticket #42 says the export command swallows write errors and must exit with a nonzero code on write failure. The change in `cli/export.py` touches the shared writer and changes LF to CRLF. Neither source specifies line endings.

Write the following derived table in `.ai/qualityprobe/design/export.spec.md`. Retain the header check. Ask the requirement owner about line endings. If the design already requires LF, reuse that confirmed requirement even if the implementation now emits CRLF.

~~~markdown
# Export command

## Empty results
EXP-01 comes from "Empty results" in docs/export.md. The change affects write_rows in cli/export.py.

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| EXP-01 | Export | Exporting an empty list writes the header. |

## Write failure
EXP-02 comes from "Write failure" in ticket #42. The affected entry point is export in cli/export.py.

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| EXP-02 | Export | The export command returns a nonzero exit code if the destination write fails. |

## Line endings
EXP-03-Q comes from the diff for write_rows in cli/export.py. Compare the bytes for the same row to distinguish LF from CRLF. Does the caller require a particular line ending?

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| EXP-03-Q | Export | Which line ending should the exporter use for a single row? |
~~~

[Export and check](../SKILL.md#run-acceptance-in-a-consumer-project) all three rows. If the only passing evidence is for the write failure, expect `MISSING EXP-01`, `PASS EXP-02`, and `PENDING EXP-03-Q`. Coverage and Reach are both 1/2.

## Expectations for both builds

During design, record the intended observations as plain Markdown above the derived tables. A fix can have both a defect to distinguish and existing behavior to preserve. For each ID, give the trigger, the actual observation point, and the expected outcome on each build.

| ID | Purpose | Input and observation | Before and after |
|---|---|---|---|
| EXP-02 | Fix | Trigger a write error via the export command and read its exit code. | The old build incorrectly exits 0. The new one must exit nonzero. |
| EXP-01 | Preserve | Export an empty list via the same command and read the first line. | Both builds must emit the same header. |
| EXP-03-Q | Pending | The output bytes differ and the sources give no rule. | Leave this unbound until the owner decides. |

Put two named assertions in one self-contained test file. Bind each to its confirmed ID. Invoke the actual build via `QUALITYPROBE_TARGET`, keeping dependencies, inputs, and initial state identical. Set `before_target` and `after_target` to paths to the two local builds. Run a [historical defect comparison](historical-defects.md) with one `--preserve` per behavior to retain.

```sh
artifacts=.ai/qualityprobe
"$probe" challenge EXP-02 "$artifacts/design" "$artifacts/tests/test_export.py" \
    "$before_target" "$after_target" --preserve EXP-01 --artifacts "$artifacts"
```

The CLI freezes the test file, runs one batch per build, and prints both archive paths. Expect `DISTINGUISHED` for EXP-02 when the old build fails a business assertion and the same cases pass on the new build. Expect `PRESERVED` for EXP-01 when all named cases match and pass on both. If EXP-01 fails on the new build, the report shows both the fix and the regression and exits 1.

If the defect passes on both builds, revisit the inputs and assertions. Record any preexisting failure of a preservation case. Investigate skips, gaps, errors, and differing case sets using both archives. Identify any unavailable build. For native frameworks, import each JUnit report using the matching build ID and compare by the same criteria.

Keep real historical comparisons, synthetic fault experiments, and inconclusive results distinct. Report these experiments separately from the current build's Coverage and Reach, which come from its regular acceptance batch.
