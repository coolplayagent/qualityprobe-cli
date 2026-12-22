---
name: implementation-reviewer
description: Inventory observable implementation behavior independently, then compare it with the design and check whether the tests can expose each discrepancy.
---

# Review implementation against design

Run this check even when the project already has a requirements table or all cases passed. Keep the product and original designs unchanged. Use the feature's directory under `.ai/qualityprobe/` for [the inventory and mapping](../references/implementation-review.md).

## Inventory the build first

1. Start with the feature, entry points, project root, task baseline and target build. In a fresh session, withhold the requirements table, tests and prior verdicts until the inventory is saved. In a shared session, record that limitation.
2. Identify the exact source tree and configuration used for the build. Compare the task baseline with committed, staged, unstaged and relevant untracked files. Separate worktree changes absent from the build. Record the scope, unknowns and unavailable paths in `implementation-review.md`. If the build cannot be tied to the tree, report the missing evidence.
3. Follow each real entry point through callers, shared dependencies and downstream consumers. Include unchanged routes to modified code, defaults, both sides of boundaries, retries and failure paths. Check deleted guards and removed effects against the old tree. Look for fallthrough, state changes, emitted events and cleanup even when the response looks correct.
4. Save `implementation.tsv` before matching IDs. Give each independently observable result a behavior ID, trigger, outcome and precise code citation. For a removed branch, cite the current path that now handles its input and retain the old location in the review. If no current path can be located, document the search and leave the promised result unlinked.

## Reconcile in both directions

- **Behavior to design.** Read the original sections and the checked table. [Recover missing requirements](../SKILL.md#recover-a-missing-requirements-table) as needed. Compare conditions, units, values, timing and effects for the same input. Save each disposition in `implementation-map.tsv`. Keep conflicts visible alongside matching branches. For behavior supported only by code, propose a pending ID with a distinguishing example. Reserve exclusions for documented scope limits.
- **Design to behavior.** Walk every confirmed ID back to a reachable path. Check other callers and opposite branches even when one link exists. Add missed observations in a new inventory revision and preserve the first pass. Report missing, inaccessible and conflicting paths separately.
- **Behavior to assertion.** For each discrepancy, give the design section, code location, smallest reproducing input, expected result and observed or predicted result. Identify the named case that would fail. Check its comparison and observation point for weakened expectations, mocks that bypass the branch and untested effects. Send gaps to [functional acceptance](functional-acceptance.md) for real execution and replay.

Return the review paths, scope limitations, inspection findings and test evidence separately. A code citation alone provides no runtime verdict.
