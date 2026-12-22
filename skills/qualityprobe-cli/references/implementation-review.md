# Check both directions of a design review

Follow the [implementation reviewer](../agents/implementation-reviewer.md) even if a complete table exists. Save the independent code inventory first, then reconcile it with the design. Keep both inputs, the source revision and the inspection output with the selected batch. On older CLIs without `inspect.implementation.v1`, check both directions manually and disclose the limitation.

## Two review files

Use UTF-8 TSV with the exact headers shown below. Each row must carry the exact target `--revision`. Fields retain spaces, including indentation in excerpts. Omit padding, tabs within fields and blank values. Save both files under the feature's artifact directory.

- In `implementation.tsv`, give each observable result its own unique `behavior_id`. Record the trigger and outcome in `observation`. Use a source path relative to `--code-root` (default current directory), a one-based line or inclusive range such as `L3-L5`, and an exact excerpt from one cited line.
- In `implementation-map.tsv`, give each behavior one disposition. Several behaviors can point to the same specification. Use `aligned` or `conflict` with a confirmed ID, `pending` with a pending ID, or `excluded` with a concrete scope reason. Review each exclusion. Keep unmapped observations in the inventory until resolved.

Use the [fixed evidence index](case-plan.md#verify-and-replay) for this build. Include the reviewed case plan and decision options when applicable.

```sh
"$probe" inspect "$before_design" "$design" --revision "$build_id" --evidence "$evidence" \
  --implementation "$artifacts/implementation.tsv" --mapping "$artifacts/implementation-map.tsv" \
  --code-root "$code_root"
```

| Finding | Next check |
|---|---|
| `MISSING_IMPLEMENTATION` | No aligned or conflicting behavior links to a confirmed ID. Check the entry point and document missing paths. |
| `UNMAPPED_BEHAVIOR` | Revisit the original design for the unclassified behavior. |
| `IMPLEMENTATION_CONFLICT` | Run a distinguishing input through the real build, even if another case passed for this ID. |
| `IMPLEMENTATION_PENDING` | Resolve the design decision before accepting the observed behavior. An unrelated pending specification alone does not block the review. |

Any of these findings yields exit 1. Coverage and Reach still describe the matching batch. Invalid inputs or stale quotes yield exit 2. The CLI checks citations and links. Reviewers must still check for missing observations, stale code outside excerpts and incorrect classifications.

## A passing suite misses a boundary and a side effect

Create a fresh `.ai/qualityprobe/refund-demo/` directory. Save the next four blocks there as `refund.spec.md`, `refund.py`, `implementation.tsv` and `implementation-map.tsv`, respectively.

```markdown
# Refunds
## Positive integer amounts

<!-- qualityprobe:requirements -->

| ID | Module | Description |
|---|---|---|
| REF-01 | Refund | Accept amounts below 100. |
| REF-02 | Refund | Reject amounts of 100 or more. |
```

```python
def refund(amount, events):
    if amount > 100:
        return "rejected"
    events.append("notify")
    return "accepted"
```

```tsv
revision	behavior_id	source	anchor	quote	observation
demo-1	B1	refund.py	L5	return "accepted"	Amounts below 100 are accepted.
demo-1	B2	refund.py	L2-L3	return "rejected"	Amounts above 100 are rejected.
demo-1	B3	refund.py	L2	if amount > 100:	An amount of 100 falls through and is accepted.
demo-1	B4	refund.py	L4	events.append("notify")	Every acceptance queues a notification.
```

The incomplete mapping deliberately omits B4.

```tsv
revision	behavior_id	disposition	target
demo-1	B1	aligned	REF-01
demo-1	B2	aligned	REF-02
demo-1	B3	conflict	REF-02
```

Run this example from the project root with [the bundled CLI](../SKILL.md#run-acceptance-in-a-consumer-project) and pytest. It uses the same design on both sides and deliberately tests only 99 and 101.

```bash
(
set -eu
artifacts=.ai/qualityprobe/refund-demo
design="$artifacts/refund.spec.md"
mkdir -p "$artifacts/tests"
cat > "$artifacts/tests/test_refund.py" <<'PY'
from pathlib import Path
from runpy import run_path
import pytest

refund = run_path(str(Path(__file__).resolve().parents[1] / "refund.py"))["refund"]

@pytest.mark.spec("REF-01")
def test_below():
    assert refund(99, []) == "accepted"

@pytest.mark.spec("REF-02")
def test_above():
    assert refund(101, []) == "rejected"
PY
"$probe" specs export "$design" --output "$artifacts/specs.tsv"
"$probe" specs check "$design" "$artifacts/specs.tsv"
"$probe" verify --design "$design" --revision demo-1 --artifacts "$artifacts" 2>"$artifacts/verify.log"
relative=$(sed -n 's/^Run evidence: //p' "$artifacts/verify.log")
evidence="$artifacts/$relative"
"$probe" coverage --design "$design" --evidence "$evidence"
"$probe" inspect "$design" "$design" --revision demo-1 --evidence "$evidence" \
  --implementation "$artifacts/implementation.tsv" --mapping "$artifacts/implementation-map.tsv" \
  --code-root "$artifacts"
)
```

Expect Coverage and Reach of 2/2. Inspection exits 1 with a conflict for B3 and an unmapped behavior for B4.

Append a separate REF-02 test asserting `refund(100, []) == "rejected"`. [Verify and replay the new batch](../SKILL.md#run-acceptance-in-a-consumer-project) with revision `demo-1`, keeping the first batch for comparison. Both commands now exit 1 with REF-02 failing, Coverage 1/2 and Reach 2/2. Ask whether acceptance should queue a notification. Keep that decision pending until confirmed.
