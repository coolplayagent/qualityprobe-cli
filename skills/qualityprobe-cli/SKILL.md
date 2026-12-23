---
name: qualityprobe-cli
description: Apply when designing or revising a feature, implementing a change or bug fix, or checking a build before handoff or during a quality audit. Compare design and implementation in both directions. Use Hypothesis properties, required boundaries and counterexamples to expose mismatches. Verify confirmed behavior with pytest or JUnit evidence and report failed or untested behavior against a target build and design baseline.
metadata:
  short-description: Compare design and implementation, test confirmed behavior, and identify gaps for a build.
  version: "0.13.0"
  author: stevetdp
  maintainer: coolplayagent
  license: MIT
  homepage: https://coolplayagent.github.io/qualityprobe-cli/
  repository: https://github.com/coolplayagent/qualityprobe-cli
  documentation: https://github.com/coolplayagent/qualityprobe-cli/tree/main/docs
  platforms: "linux-x86_64, linux-aarch64, windows-x86_64, windows-aarch64"
  runtime: Python tests use pytest. Property tests also use Hypothesis. JUnit XML import and offline replay need only the bundled CLI.
---

# Qualityprobe CLI

| Stage | Work and deliverables |
|---|---|
| Design or revision | Locate and freeze the source. Give independently testable outcomes separate IDs. Review the source for omissions and deliver the checked baseline, citations, and open decisions. |
| Implementation, fix, or refactor | [Inventory implementation behavior](#compare-implementation-and-design). [Recover missing requirements](#recover-a-missing-requirements-table) and reconcile both directions. Select required cases, run named assertions through real entry points, and replay the same batch. Report failures, gaps, and evidence paths. |
| Handoff or quality audit | Match the design, implementation review, build, and batch. Report Coverage, Reach, failed and missing IDs, and evidence paths. List pending decisions separately. Identify any evidence needed to assess the requested build. |

Keep all generated files under `.ai/qualityprobe/` at the consumer project root. Treat original designs, existing tests, and native reports as inputs. Put derived tables in `design/`, new tests in `tests/`, and defect comparisons in `challenges/` under that directory. Use separate subdirectories for independent features or concurrent tasks.

Specify one observable business outcome per ID. A request can return the expected status code while leaving the wrong state. If the source promises both, give each a separate ID so an untested outcome appears as `MISSING`. When two plausible readings differ, show one distinguishing example and ask the requirement owner to decide before treating either as confirmed.

## Find the design

Start with the project root, the feature name, requirement ID, or behavior, and any CloudDevOps feature (FE) number. If independent sessions are available, send only the [design locator instructions](agents/design-spec-locator.md), root, and feature to a fresh session. Otherwise follow the same read-only search yourself.

Check `codespec/`, `specs/`, submodules, README files, and project indexes. Match the actual text, including documents with custom names, no template, or no requirements table. For CloudDevOps, use `cdo` to retrieve the full Wiki and complete the [nine-chapter review](references/fe-wiki-review.md). Distinguish commitments, placeholders, and explicit exclusions.

Return paths, sections, and reasons for each match. If candidates describe different features, ask one question that separates them. When nothing matches, report the locations and terms searched.

## Compare implementation and design

For a change, consistency review or audit, use the [implementation reviewer](agents/implementation-reviewer.md) even if a table already exists and every test passes. In a fresh session, give the reviewer the scope, entry points, baseline and target source tree first. Save the behavior inventory before comparing it with the requirements and tests.

1. Follow changed and preserved paths through callers, state writes and external effects. Record removed behavior and separate changes absent from the target build. Keep [the inventory and mapping](references/implementation-review.md) under the feature's artifact directory.
2. Check each confirmed expectation against reachable code. Then account for each observed behavior, including unrequested side effects. Keep the documented expectation when code conflicts. Record code-only behavior as unresolved until the owner decides.
3. For each discrepancy, supply the smallest distinguishing input and compare expected and observed results at the real entry point. Audit same-name cases for removed or weakened assertions. Report static findings separately from test results. If the implementation or matching build is inaccessible, identify the unverified paths and continue the available checks.

## Recover a missing requirements table

Reuse the confirmed table for the relevant feature and version. If incomplete, preserve applicable IDs and fill the gaps in a derived table. If absent, create `design/<feature>.spec.md` in the current artifact directory.

1. Compare the task baseline with committed, staged, unstaged, and relevant new files. Follow affected entry points and callers back to existing contracts. Include behavior that must survive a refactor.
2. Map each change to a source section or explicit request. Keep the documented expectation even when the implementation disagrees. Mark behavior inferred only from code or tests with a `-Q` ID. Record any unsuccessful search and start from the request and known changes.
3. Above each table, identify the sources and change locations. List added, revised, removed, and preserved behavior. For fixes, state what each build should do for both the defect and [behavior to preserve](references/change-baseline.md).

Use the [design constraint reviewer](agents/design-constraint-reviewer.md) to extract requirements from flows, fields, and reliability tables. Export the initial list before reviewing paired definitions, terminal states, periodic updates, and repeated triggers. Check first-write prerequisites and possible overlap between source and destination. Keep unresolved rows under `-Q` IDs, name the missing value or decision, and leave them unbound until confirmed. The text `TBD` alone does not mark a row pending.

## Turn requirements into assertions

Read confirmed tables in place. For extracted or amended tables, preserve the original heading path and source location. Use exactly `ID | Module | Description` under a heading. Put `<!-- qualityprobe:requirements -->` in its own paragraph immediately before each table. IDs must be unique across the baseline. A directory scan includes all `*.spec.md` files recursively. A single Markdown file also works.

- Map verbatim quotes to confirmed IDs, pending IDs, or reasons for exclusion in [source-trace.tsv](references/source-review.md). Have the [source reviewer](agents/source-reviewer.md) enumerate outcomes independently before comparing the table and mapping. Resolve omissions, unsupported expectations, and missing materials.
- Export confirmed and pending rows together. Check the export and trace the citations. When the source or a decision changes, update the table, mapping, and affected assertions together.
- For handoffs, [pin the reviewed sources](references/source-review.md#pin-the-reviewed-sources) with `specs trace --write-lock`. Check the lock before reuse. Inspect changed and newly added documents, then save a new lock after review.

| Method | Use it when | Check |
|---|---|---|
| Example | The input and outcome are concrete. | Invoke the real entry point and compare the complete result, including missing items and exit status where relevant. |
| [Property](references/property-testing.md) | A rule covers many inputs, combinations or action sequences. | Derive an independent expectation. Pin inputs that distinguish competing branches, generate valid variations with Hypothesis and compare every result. Retain final counterexamples. |
| Integration | A flow crosses modules. | Start at the user entry point and check the final state. For example, unpack a release, run its CLI, and verify each result. |

Use [test design](references/test-design.md) and the [acceptance agent](agents/functional-acceptance.md). Attach one `@pytest.mark.spec("ID")` to each named pytest case and compare business results explicitly in the test module. One ID may have several cases. Share fixtures or mark separate `pytest.param` values when multiple IDs use the same setup.

For a property, identify the smallest input where the design and a plausible implementation differ. Require it with `@pytest.mark.probe_example("at limit", amount=100)` on a directly collected `@given` test when supported. Check both sides of the limit. For a retry, compare the response and the persisted effect separately. Report the ID, design rule, concrete input, expected result and actual difference. Investigate `unchecked` samples and missing required inputs before declaring success.

For [JUnit XML](references/native-junit.md), use repeated `spec_id` properties and `verify --binding shared` only when a single native case actually verifies every listed ID. See [Go and GoConvey](references/go-test.md), [Java, GoogleTest, Rust, and Node.js](references/native-frameworks.md), and [historical defect comparisons](references/historical-defects.md).

## Run acceptance in a consumer project

Run from the project root. Set `design` to the confirmed Markdown file or design directory. Adjust the installation prefix as needed. On Linux or WSL, select the binary for the host architecture.

```sh
arch=$(uname -m)
if [ "$arch" = arm64 ]; then arch=aarch64; fi
probe="$HOME/.codex/skills/qualityprobe-cli/assets/linux-$arch/qualityprobe-cli"
```

On Windows, use `& $probe` in PowerShell, for example `& $probe verify --design $design`.

```powershell
$arch = switch ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
    'X64'   { 'x86_64' }
    'Arm64' { 'aarch64' }
    default { throw "Windows x64 or ARM64 is required" }
}
$probe = "$HOME/.codex/skills/qualityprobe-cli/assets/windows-$arch/qualityprobe-cli.exe"
```

Run `"$probe" version` and `"$probe" capabilities --format json` offline. The aliases `--version` and `-V` work since v0.8.0. Use `schema_version` to interpret the `capabilities` array. For older binaries, report any unverified requirement and document any manual checks.

| Operation | Capability |
|---|---|
| Import native XML | `verify.junit.v1` |
| Check each returned Hypothesis example and display final counterexamples | `verify.hypothesis.v1` |
| Require named inputs on a property | `verify.probe-example.v1` |
| Recheck old counterexamples on the new implementation | `challenge.counterexamples.v1` |
| Compare builds and check preserved IDs | `challenge.v1`, `challenge.preserve.v1` |
| Write or check a source lock | `specs.trace-lock.v1` |
| Export or check required bindings | `cases.plan.v1` |
| Read the fixed index from `Run evidence` | `verify.run-evidence.v1` |
| Replay a selected index | `coverage.evidence.v1` |
| Check the implementation inventory against the design | `inspect.implementation.v1` |
| Require decision references | `inspect.require-decisions.v1` |
| Omit passing details | `report.problems-only.v1` |

Set `source_root` to the root used by the relative paths in the trace. Use a separate `.ai/qualityprobe/<FE>` for each feature when needed. Stop on any export, check, or trace error.

```sh
artifacts=.ai/qualityprobe
design="$artifacts/design"
source_root=.
"$probe" specs export "$design" --output "$artifacts/specs.tsv" &&
  "$probe" specs check "$design" "$artifacts/specs.tsv" &&
  "$probe" specs trace "$design" "$source_root" "$artifacts/source-trace.tsv"
```

For critical paths, regressions, sharding, or selective runs, review a [required case plan](references/case-plan.md) before execution. Add `--case-plan "$artifacts/case-plan.tsv"` to both `verify` and `inspect` when a plan exists. Without an independent plan, disclose the scope limitation.

Set `build_id` to the actual build or deployment under test. For Python tests, install pytest and, for property tests, Hypothesis. Set `QUALITYPROBE_PYTHON` to select the interpreter. Tests default to `$artifacts/tests/`. Use `--tests PATH` for an alternative or `--junit FILE` for native reports. The following Bash example uses an exclusive artifact directory and a CLI supporting fixed indexes.

```bash
status=0
"$probe" verify --design "$design" --artifacts "$artifacts" --revision "$build_id" \
  2>"$artifacts/verify.log" || status=$?
cat "$artifacts/verify.log" >&2
if [ "$status" -le 1 ]; then
  relative=$(sed -n 's/^Run evidence: //p' "$artifacts/verify.log")
  evidence="$artifacts/$relative"
  "$probe" coverage --design "$design" --evidence "$evidence"
else
  (exit "$status")
fi
```

Replay both complete successes (0) and complete batches with failures, gaps, or no confirmed IDs (1). On input or tool errors (2) or an interrupted run, stop and investigate. The latest index may still point to an earlier run. On older CLIs, read the run directory from the first field of the second line of `$artifacts/evidence.tsv` only when no other writer could have replaced it. Keep the fixed `runs/run-.../evidence.tsv` path, specification snapshot, reports, logs, and checksums.

## Audit a build

Identify the previous design, target build, and fixed evidence index. If the previous scope must be retained and only its archive remains, export and review that plan before testing the new build. If the project confirms unchanged design and only the old snapshot remains, use `specs check "$design" "$previous_run/specs.tsv"` before comparing the same design on both sides. State that only snapshot equivalence was checked. Otherwise recover the previous design or report the missing baseline.

```sh
"$probe" coverage --design "$design" --evidence "$evidence"
"$probe" inspect "$before_design" "$design" --revision "$build_id" \
  --evidence "$evidence" --case-plan "$artifacts/case-plan.tsv"
```

- For [implementation reviews](references/implementation-review.md), add `--implementation "$artifacts/implementation.tsv" --mapping "$artifacts/implementation-map.tsv" --code-root "$code_root"` to `inspect`. Use the exact target tree. Report missing links, unmapped behaviors, conflicts, pending behavior and exclusion reasons even when Coverage is complete. On older CLIs, reconcile both files manually.
- Omit `--case-plan` if none was approved. On older CLIs, use `coverage "$run/specs.tsv" "$run/evidence.tsv" --design "$design"`. Never substitute a different batch for missing or invalid evidence.
- Check the build, baseline, and required scope before attributing counts to a target. List affected IDs, reasons for any mismatch, missing evidence, and cases marked `absent`.
- Report changes to the confirmed denominator. Check removals, reversions to pending, and changed expectations. For `--decisions FILE`, use a TSV headed `spec_id` and `decision_ref`, keyed by the ID on each change. With `--require-decisions`, unresolved required references yield `NEEDS_REVIEW` and exit 1 even when every current test passes. Check the actual decisions separately.
- Use `--problems-only` for a concise view. Full replay restores passing details. Lead with `FAIL` and `MISSING` IDs, source sections, cases, evidence paths, and reproducing inputs. Then report Coverage (all obligations passed) and Reach (at least one business assertion passed or failed), each over confirmed IDs. List `PENDING` separately. For defects discovered later, [trace the missed behavior](references/historical-defects.md#investigate-a-defect-found-after-handoff).
