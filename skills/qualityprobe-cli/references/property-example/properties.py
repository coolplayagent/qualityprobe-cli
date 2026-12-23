"""Copy to tests/test_refunds.py. Keep refund.py beside the tests directory."""
import os
from pathlib import Path
from runpy import run_path

import pytest
from hypothesis import example, given, settings, strategies as st


target = os.environ.get("QUALITYPROBE_TARGET", Path(__file__).resolve().parents[1] / "refund.py")
Refunds = run_path(str(target))["Refunds"]
explore = settings(max_examples=32, derandomize=True, deadline=None)
valid = st.integers(min_value=1, max_value=99)


@pytest.mark.spec("REF-ALLOW")
@explore
@example(amount=99)
@given(amount=valid)
def test_valid_request(amount):
    actual = Refunds().submit("first", amount)
    assert actual == "accepted", f"expected=accepted actual={actual}"


@pytest.mark.spec("REF-LIMIT")
@pytest.mark.probe_example("at limit", amount=100)
@explore
@example(amount=101)
@given(amount=st.integers(min_value=101))
def test_rejection(amount):
    actual = Refunds().submit("first", amount)
    assert actual == "rejected", f"expected=rejected actual={actual}"


@pytest.mark.spec("REF-REPLY")
@explore
@given(amount=valid, intervening=st.lists(valid, max_size=4))
def test_lost_reply(amount, intervening):
    service = Refunds()
    service.submit("first", amount)  # Simulate losing a committed reply.
    for index, other in enumerate(intervening):
        service.submit(str(index), other)
    actual = service.submit("first", amount)
    assert actual == "accepted", f"expected=accepted actual={actual}"


@st.composite
def histories(draw):
    # One amount per key. Generate valid histories without filtering retries.
    amounts = draw(st.lists(valid, min_size=1, max_size=5))
    keys = draw(st.lists(st.integers(0, len(amounts) - 1), min_size=1, max_size=12))
    return [(str(key), amounts[key]) for key in keys]


@pytest.mark.spec("REF-TOTAL")
@explore
@example(events=[("a", 1), ("a", 1)])
@example(events=[("a", 40), ("b", 40), ("a", 40)])
@given(events=histories())
def test_posting(events):
    service = Refunds()
    seen, expected = set(), 0
    for step, (key, amount) in enumerate(events, start=1):
        service.submit(key, amount)
        if key not in seen:
            seen.add(key)
            expected += amount
        actual = service.total()
        assert actual == expected, f"step={step} key={key} expected={expected} actual={actual}"
