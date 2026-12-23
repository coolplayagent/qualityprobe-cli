---
name: functional-acceptance
description: Derive observable assertions from confirmed requirements, exercise the real implementation with pytest or native tests, and replay Coverage and Reach for the selected build.
---

# Verify confirmed behavior

If no checked baseline is available, [recover the requirements table](../SKILL.md#recover-a-missing-requirements-table), export it, and validate the result.

Use the supplied `design` and `artifacts` paths. The default directory is `.ai/qualityprobe`. A feature-specific directory might be `.ai/qualityprobe/FE-123`. Read `$artifacts/specs.tsv` and [check any source lock](../references/source-review.md#pin-the-reviewed-sources) before relying on the original review. For each confirmed ID, derive the preconditions, observable result, and a plausible violation from the design. Return combined independent outcomes to the author for separate IDs and a fresh export.

- Check the [implementation review](implementation-reviewer.md) for competing branches, unaccounted effects and weak assertions. For a conflict, add a case at the distinguishing input. Keep the expected result grounded in the design. Do not bind pending behavior or count static observations as test results.
- Select a real entry point. For [Hypothesis properties](../references/property-testing.md), derive an independent rule and at least one distinguishing input from the source. Require critical boundaries by name. Reset state for each example, compare every normal return and check state after each relevant action. Test a plausible single fault and an alternative valid implementation when available.
- For fixes, freeze [the changed behavior and preserved contracts](../references/change-baseline.md#expectations-for-both-builds). With both local builds, pass the defect ID to `challenge` and each preserved ID with `--preserve`. Expect a business assertion to fail before the fix and pass afterward. The same named preservation cases must pass on both sides. For a pure refactor, verify both builds separately and compare by ID. Give both versions, results, and evidence paths.
- For multiple critical cases or shards, [review the required bindings](../references/case-plan.md) using a complete prior batch or a pre-execution inventory. Pass the same approved `--case-plan` to verification and inspection. Distinguish receipt, reach, and acceptance. Name missing bindings.
- In `$artifacts/tests/`, use `@pytest.mark.spec("ID")` and an explicit `assert` on the actual business result in the test module. Internal self-checks, fixture setup, and `assert True` cannot establish that outcome. Reuse [named JUnit evidence](../references/native-junit.md) for native tests. Keep inaccessible outcomes in scope and explain the gap. See [test design](../references/test-design.md).
- Run `verify --design "$design" --artifacts "$artifacts"` with the bundled CLI. Add `--revision "$build_id"` for a build audit. On exit 0 or 1, join the `Run evidence` path from stderr to the artifact directory and replay using `coverage --design "$design" --evidence "$evidence"`. See [older CLI guidance](../references/case-plan.md#verify-and-replay). On exit 2, preserve the error and stop.
- Report each `FAIL` and `MISSING` first, with ID, section, case or missing evidence, and path. For properties include the final input, expected and actual outcomes, first unchecked input, missing named examples and any unverified counterexamples. Then give Coverage, Reach, and a separate list of `PENDING` items.
