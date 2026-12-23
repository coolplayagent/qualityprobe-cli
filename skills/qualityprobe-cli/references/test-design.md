# Turn a requirement into a reviewable assertion

## Examples

Choose inputs, expected outputs, and side effects that distinguish a correct implementation from a plausible fault. For example, given confirmed requirements A and B with passing evidence only for A, check the 1/2 fraction, B's ID, its missing status, and exit code 1. A startup check would miss an incorrect denominator. Mark the test with its requirement ID.

### Positive and negative cases

Suppose cumulative refunds must never exceed the amount paid. On a payment of 100, request refunds of 40, then 60, then 1. Read back the cumulative amount, check the cap, and record state before and after the last request. If the design leaves rejection versus partial refund open, avoid asserting a particular status code. Also verify that a valid request succeeds so a system that rejects everything cannot pass the suite. For resources, retries, and timeouts, check both the response and the business effect at the documented terminal state or observation time.

Before execution, identify a faulty implementation the test should reject and a valid alternative it should accept. Use `challenge` with a historical fix or a local synthetic fault. Record these comparisons separately. If neither is runnable, report that the test's ability to distinguish the fault remains unverified.

Check the actual failure location in the log. When an exception is expected, capture it and compare the type or business fields explicitly in the test module. Direct calls to `pytest.fail` there, and unmet expectations expressed with `pytest.raises` or `pytest.warns`, can record business failures. Internal product assertions, setup checks, and standalone literal assertions provide insufficient evidence. Helpers can invoke the product and read values. Keep the final comparison in the test module. The CLI cannot establish that an expression truly checks product behavior.

## Property tests

Derive the invariant and its preconditions from the requirement before choosing a distribution. For coverage, generate a nonempty set of unique IDs, select a subset for evidence, and include duplicates, failures, gaps, and reordered records. Avoid generators that always produce exactly one pass per ID. Compute the expected result independently. For example, use sets to find IDs with evidence and only passing outcomes, compare them with the reported IDs, then check that duplicating the batch leaves the report unchanged.

Use the [property testing guide and runnable refund example](property-testing.md) to pin a boundary, check independent outcomes and recheck a counterexample on a fix. Include empty inputs when valid. Prefer generating valid sequences directly over discarding most attempts. An unchecked branch can hide the only distinguishing value.

Turn minimized Hypothesis counterexamples into fixed regression cases. Review the generated domain, which boundaries actually occurred, and whether failing inputs replay. Multiple generated samples for one requirement still count as one requirement.

### Action sequences and retries

For each step, record the prior state, action, response, resulting state, and external effects. If a transaction posts but the response is lost, check both the ledger and the response to the retry. Require a replay to avoid double posting only when the source promises idempotence. Trace timeout limits and tolerances to a source as well.

Obtain expectations from the original text, small hand-worked examples, or an independent simplified model. A helper using the production calculation can reproduce the same mistake. Keep the first failing input, build, log, and batch path. Record reruns separately so a later pass cannot hide an earlier failure. For order-dependent defects, retain the shortest reproducing sequence and its starting state.

## Integration tests

Choose a component boundary relevant to prior failures. For packaging, exercise extraction, file discovery, and CLI output from a directory outside the repository using only release files. Check the exit code, individual results, and evidence paths. A reviewer should be able to open the log and verify that the named cases ran. A case labeled `integration` must exercise the actual component boundary in the design.

## Review the evidence

The designer supplies the ID, input domain, observable assertion, and test entry point. The reviewer reads the same source section, checks that the assertion detects a concrete faulty implementation, and records the counterexample or missing evidence. The CLI summarizes actual results by ID.

For example, REFUND-02 caps cumulative refunds at the payment amount after each successful refund. Use the product's test client to exercise real order behavior in isolation. Generate repeated small amounts and over-limit requests. Create a fresh order per sample and read its state after each request. Use a separate requirement for successful valid refunds to detect implementations that reject all requests.

```python
import pytest
from hypothesis import given, strategies as st


@pytest.mark.spec("REFUND-02")
@given(st.lists(st.integers(min_value=1, max_value=150), min_size=1))
def test_total_refunded_is_bounded(amounts):
    order = client.create_paid_order(amount=100)
    for amount in amounts:
        client.request_refund(order.id, amount)
        assert client.read_order(order.id).total_refunded <= 100
```

Supply `client` from the consumer project. Use an isolated test instance so each sample can replay independently. Read failing inputs and assertions from the batch's `pytest.log`.
