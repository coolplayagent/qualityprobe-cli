# Find a design mismatch with a property

Start with a confirmed rule and the smallest input that would expose a plausible fault. For "reject 100 units or more", 99 and 101 both pass an implementation using `> 100`. Requiring 100 exposes the missing equality case. Check legal requests too, since an implementation that rejects everything satisfies the rejection rule alone.

## Derive the comparison

Record the section, ID, initial state, valid inputs, independent expectation and a possible violation before choosing strategies. Leave ambiguous outcomes pending. A production helper used on both sides can reproduce the same error.

| Design rule | Generate and require | Compare at the real entry point |
|---|---|---|
| Threshold or decision table | Exact boundary, neighbors and combinations where one condition changes the result | Compare the actual decision to the documented outcome for that partition. Include an allowed request. |
| Duplicates or order should have no effect | Empty and mixed batches, duplicate identities, permutations | Derive expected IDs and outcomes using sets. Then compare each transformed batch to the original. Two equally wrong reports can match. |
| Retry after a lost reply | Commit once, lose the reply, interleave other keys and retry the original key | Check the promised response and the persisted effect under separate IDs. Check equal amounts under different keys. |
| State depends on history | Short sequences of valid actions from a known state, including returns to earlier states | Advance a small model one step at a time. Compare externally visible state at every required observation point. Include the first divergent step in the assertion. |

Build valid sequences directly. Reset the service for each example, including shrink attempts. Keep the final comparison in the test module. Check every normal return. A branch that just returns will leave a gap. `assume` discards the whole example, including successful checks made before it. Do not filter out the boundary being tested.

## Require a distinguishing input

Check `capabilities --format json` for `verify.hypothesis.v1` and `verify.probe-example.v1`. This example uses the [example tests](property-example/properties.py) and a fresh `Refunds` instance per call. The generated domain deliberately starts above the boundary.

```python
@pytest.mark.spec("REF-LIMIT")
@pytest.mark.probe_example("at limit", amount=100)
@given(amount=st.integers(min_value=101))
def test_rejection(amount):
    actual = Refunds().submit("first", amount)
    assert actual == "rejected", f"expected=rejected actual={actual}"
```

Place the marker on a directly collected `@given` case. Use a unique printable label per node and supply every generated argument by name. Omit fixtures, `self` and pytest parameters. Use inputs allowed by the design. Like [Hypothesis explicit examples](https://hypothesis.readthedocs.io/en/latest/tutorial/replaying-failures.html), they can fall outside the strategy. An invalid declaration on a bound test stops collection with exit 2. A standalone pytest run or older CLI does not inject this marker. Use `@example` or a separate named test there.

Each required input must actually reach an effective assertion. Filtered, skipped and unchecked inputs leave a gap. Disabling the explicit phase leaves the named obligation `MISSING` even when generation happens to hit the value. Use [the case plan](case-plan.md) for independent review of required nodes. A marker lives in test code, so review deletions too. Use a separately named node when a boundary needs its own binding.

## Run the example

Set `probe` as in [the CLI setup](../SKILL.md#run-acceptance-in-a-consumer-project). Install pytest and Hypothesis in the interpreter selected by `QUALITYPROBE_PYTHON`. The example includes a [design](property-example/refund.spec.md), [three synthetic faults](property-example/before.py), [a correction](property-example/after.py) and [independent tests](property-example/properties.py). Run both blocks from the consumer root in one Bash session. Adjust `skill` to the installed directory.

```bash
set -eu
skill="$HOME/.codex/skills/qualityprobe-cli"
src="$skill/references/property-example"
mkdir -p .ai/qualityprobe
work=$(mktemp -d .ai/qualityprobe/refunds.XXXXXXXX)
mkdir "$work/tests"
design="$work/refund.spec.md"
test_file="$work/tests/test_refunds.py"
cp "$src/refund.spec.md" "$design"
cp "$src/properties.py" "$test_file"
cp "$src/before.py" "$work/refund.py"
cp "$src/after.py" "$work/after.py"
"$probe" specs export "$design" --output "$work/specs.tsv"
"$probe" specs check "$design" "$work/specs.tsv"
status=0
QUALITYPROBE_TARGET="$PWD/$work/refund.py" "$probe" verify \
    --design "$design" --artifacts "$work" --revision demo-before \
    2>"$work/verify.log" || status=$?
cat "$work/verify.log" >&2
test "$status" -eq 1
relative=$(sed -n 's/^Run evidence: //p' "$work/verify.log")
test -n "$relative"
status=0
"$probe" coverage --design "$design" --evidence "$work/$relative" \
    --problems-only || status=$?
test "$status" -eq 1
```

Expect Coverage 1/4 and Reach 4/4. Lead the handoff with the mismatches. Include the design section, case and fixed evidence path for each.

| ID | Distinguishing input | Expected | Actual |
|---|---|---|---|
| REF-LIMIT | `amount=100` | rejected | accepted |
| REF-REPLY | Retry one committed unit after losing its reply | accepted | duplicate |
| REF-TOTAL | `[("a", 1), ("a", 1)]` | 1 unit after step 2 | 2 units |
| REF-TOTAL | `[("a", 40), ("b", 40), ("a", 40)]` | 80 units after step 3 | 120 units |

Read `property` under the affected case. `checked` and `unchecked` count normal returns, including repeated calls during exploration and shrinking. They do not increase Coverage, Reach or the number of required bindings. The first unchecked input appears separately. Generator self-checks, assumptions and product-internal assertions cannot establish acceptance. A final business failure gives `FAIL` even alongside a gap. An execution error alone leaves `MISSING`. Review the assertion itself for relevance.

## Recheck the old failure

Check `challenge.counterexamples.v1`. Keep the same self-contained test and select the target through `QUALITYPROBE_TARGET`. Hold fixtures, external state, dependency versions and randomization settings constant.

```bash
"$probe" challenge REF-TOTAL "$design" "$test_file" "$work/refund.py" \
    "$work/after.py" --preserve REF-ALLOW --artifacts "$work"
QUALITYPROBE_TARGET="$PWD/$work/after.py" "$probe" verify \
    --design "$design" --artifacts "$work" --revision demo-after \
    2>"$work/after.log"
cat "$work/after.log" >&2
relative=$(sed -n 's/^Run evidence: //p' "$work/after.log")
test -n "$relative"
"$probe" coverage --design "$design" --evidence "$work/$relative" --problems-only
```

Expect `DISTINGUISHED` for REF-TOTAL, `PRESERVED` for REF-ALLOW and 4/4 on the final run. `challenge` supplies each portable final counterexample for the requested ID to the same node on the second build. A passing node must have checked the original input in an explicit example. Here `rechecked` counts two distinct histories. A repeated failure or an `UNVERIFIED_COUNTEREXAMPLE` keeps the comparison at exit 1. When the input cannot be reconstructed, isolate a portable sequence of public actions in the frozen test. Keep both archives and convert the shortest reproducer into a regression case.

Inputs are captured before mutation. Supported values include `None`, booleans, integers, finite floats, UTF-8 strings, bytes, lists, tuples and dictionaries of supported values. Snapshots are limited to depth 16, 2,048 values and 16 KiB of encoded arguments. Shared mutable containers, custom objects and interactive draws such as `st.data()` can prevent automatic replay. The collector keeps a diagnostic when available. Diagnostic text is never executed. A summary field can be shortened to 512 characters. The sealed `pytest.xml` and `pytest.log` can contain actual inputs and assertion details. Use synthetic data and avoid secrets.

For performance, keep many generated examples in one pytest run. Share immutable setup, isolate mutable state and use a small explicit set for critical boundaries. Measure elapsed time at the same example and assertion counts. Check actual inputs and final failures before comparing speeds. [Offline replay](../SKILL.md#audit-a-build) reads the sealed results without starting Python or exercising a new build.
