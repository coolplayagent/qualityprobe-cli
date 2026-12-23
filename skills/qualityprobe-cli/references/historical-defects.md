# Check reviews and assertions against historical defects

## Investigate a defect found after handoff

Choose a recently handed-off feature. Compare the original design, `specs.tsv`, acceptance report, and named tests with each defect ticket's triggering condition and user-visible consequence. For every ticket, record the design section, requirement ID or omission, original result, and corrective action.

| Evidence at handoff | Corrective action |
|---|---|
| The source promises an outcome missing from the inventory. | Add an ID under the correct section or split combined outcomes, then export again. |
| The ID was already `FAIL` or `MISSING`. | Flag it for the developer before handoff. Retest failures after the fix. For gaps, investigate skips, execution errors, or absent assertions and collect the missing evidence. |
| The ID was `PASS` but the ticket reproduces the opposite behavior. | Review the inputs and actual comparisons. Add a test that exposes the fault. Run the same assertion on both builds when available. |
| The source allowed two outcomes or gave no expectation. | Supply an input that distinguishes the alternatives and ask the requirement owner to decide before including the outcome in acceptance. |

Name any missing historical inventory or report and leave the conclusion open. Adjust extraction or assertions according to the cause. If tickets repeatedly involve the same condition combinations or state changes, build a decision table or review the transitions for that feature.

## Measure the improvement

Choose a feature that played no part in developing the rules. Retain the pre-fix design, two read-only local implementations, and historical tickets. Give reviewers only the original design. To measure the skill's contribution, use independent groups with and without the skill under the same model, input, and time budget. Keep all generated materials under `.ai/qualityprobe/`.

1. **Before revealing tickets**, record candidate issues, source locations, distinguishing business outcomes, and review time separately for each group. Give the confirmed behaviors to the test author. Freeze the candidates and test files and record revisions or digests. Keep unresolved expectations pending.
2. **After revealing tickets**, have the ticket holder check whether each candidate identifies the same trigger and user-visible consequence. Report distinct historical defects found over all historical defects, duplicate questions, questions judged irrelevant, unresolved questions, and human review minutes. Report valid new findings separately. Preserve the raw records for both groups.
3. **Test the confirmed expectations** on both versions with the same file. In the example below, a Python program accepts the paid and requested amounts and prints the amount actually refunded. Select the entry point solely through `QUALITYPROBE_TARGET`. Obtain expected values independently from the specification. Reset data between runs. Hold dependencies, inputs, and property-test randomization settings constant. Check that any failure in the log corresponds to the ticket's business behavior.

Save this example as `.ai/qualityprobe/tests/test_valid_refund.py`.

```python
import os
import subprocess
import sys

import pytest


@pytest.mark.spec("REFUND-VALID")
def test_valid_request_returns_requested_amount():
    amount = subprocess.check_output(
        [sys.executable, os.environ["QUALITYPROBE_TARGET"], "100", "40"], text=True
    )
    assert int(amount) == 40
```

```sh
"$probe" challenge REFUND-VALID .ai/qualityprobe/design \
    .ai/qualityprobe/tests/test_valid_refund.py /path/to/before.py /path/to/after.py
```

Both targets may be local executables or scripts. Invoke their real interface. The CLI copies one self-contained test file, runs the same copy twice, and records the SHA-256 of each target. Use installed clients or absolute paths for shared resources. Pin services, databases, imported packages, and other external dependencies. Never branch the assertions on target name, version, or digest.

- Exit 0 with `DISTINGUISHED` requires at least one named business failure on the old build, business outcomes for every other target case, and the same cases passing on the new build.
- Exit 1 covers passes on both sides, skipped cases, case execution errors, or a case set mismatch. If the change touches existing behavior, [use `--preserve`](change-baseline.md#expectations-for-both-builds). All matching named cases for each preserved ID must pass on both sides. Any unmet preservation condition makes a complete experiment exit 1.
- Exit 2 indicates a collection failure, invalid input, or identical target file contents.

For [Hypothesis properties](property-testing.md#recheck-the-old-failure), check `challenge.counterexamples.v1`. The same case can sample different values on the two builds. Each portable counterexample for the requested ID is supplied to the corresponding node on the new build. Exit 0 also requires a successful comparison for each old input. An input the runner cannot reconstruct or verify gives `UNVERIFIED_COUNTEREXAMPLE` and exit 1. On older builds pin the input in the frozen test and confirm both calls independently.

Every complete experiment has separate `before/` and `after/` archives. The CLI prints their paths. Set `run` to either side and replay it with the same design.

```sh
"$probe" coverage "$run/specs.tsv" "$run/evidence.tsv" --design .ai/qualityprobe/design
```

Report confirmed defects that failed before and passed after over all confirmed defects attempted. Keep the failing inputs and acceptance time. Label synthetic faults as mutation experiments. A comparison measures these assertions under the tested conditions. Broader claims need independent samples.
