"""Observe Hypothesis examples inside a single, version-bound pytest node."""
from contextlib import contextmanager
from functools import wraps
import inspect
import json
import math
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

import pytest


def recheck_inputs():
    rows = Path(__file__).with_name("recheck.tsv").read_text(encoding="utf-8")
    cases = {}
    for row in rows.split("\n"):
        if not row:
            continue
        name, arguments = row.split("\t")
        cases.setdefault(name, set()).add(arguments)
    return cases


def skip_framework_rewrites(config):
    # Plugin discovery marks the *whole* Hypothesis distribution for assertion
    # rewriting. Its internal asserts can never serve as acceptance evidence.
    # Leave pytest's plugin, consumer modules, explicit registrations and caches
    # alone. If pytest changes its hook, fall back to normal rewriting.
    hook = getattr(config.pluginmanager, "rewrite_hook", None)
    marked = getattr(hook, "_must_rewrite", None)
    if isinstance(marked, set) and "_hypothesis_pytestplugin" in sys.modules and not sys.flags.optimize:
        marked.discard("hypothesis")


def one_line(value):
    # Do not allow new report rows, terminal control sequences or unbounded diffs.
    # Preserve repeated spaces inside displayed input values.
    text = " ".join(line.strip() for line in value.splitlines() if line.strip())
    text = re.sub(r"[\x00-\x1f\x7f-\x9f\ud800-\udfff\ufffe\uffff]",
                  lambda match: ascii(match[0])[1:-1], text)
    return text if len(text) <= 512 else text[:509] + "..."


def snapshot(arguments):
    """Copy generated values *before* calling the test. Never run user serializers."""
    seen = set()
    remaining = 2048
    budget = 16384

    def pack(value, depth=0):
        nonlocal remaining, budget
        remaining -= 1
        kind = type(value)
        if depth > 16 or remaining < 0:
            raise ValueError
        if value is None or kind is bool:
            return value
        if kind is int:
            budget -= value.bit_length() // 4
            if budget < 0:
                raise ValueError
            return value
        if kind is float and math.isfinite(value):
            return value
        # Bound work even for a list repeating the same large string. encode()
        # also enforces the exact byte limit, including JSON escaping and tags.
        if kind is str and len(value) <= budget:
            budget -= len(value)
            value.encode("utf-8")  # lone surrogate pairs do not round-trip in JSON
            return value
        if kind is bytes and len(value) * 2 <= budget:
            budget -= 2 * len(value)
            return {"bytes": value.hex()}
        if kind is not tuple and kind is not list and kind is not dict:
            raise ValueError
        # Python may intern repeated tuple literals such as two identical
        # retry actions. Only aliasing mutable containers would lose state.
        if kind is not tuple:
            if id(value) in seen:
                raise ValueError
            seen.add(id(value))
        if kind is dict:
            return {"dict": [[pack(k, depth + 1), pack(v, depth + 1)]
                             for k, v in value.items()]}
        values = [pack(v, depth + 1) for v in value]
        return {"tuple": values} if kind is tuple else values

    try:
        if arguments:
            # A **kwargs consumer can observe the insertion order of its keys.
            return {key: pack(value) for key, value in arguments.items()}
    except (ValueError, RecursionError):
        pass
    return None


def encode(snapshot):
    if snapshot is not None:
        try:
            value = json.dumps(snapshot, ensure_ascii=True, separators=(",", ":"))
            if len(value) <= 16384:
                return value
        except ValueError:  # e.g. Python's integer string conversion limit
            pass
    return None


def restore(encoded):
    def unpack(value):
        if type(value) is list:
            return [unpack(v) for v in value]
        if type(value) is dict:
            if "bytes" in value:
                return bytes.fromhex(value["bytes"])
            if "tuple" in value:
                return tuple(unpack(v) for v in value["tuple"])
            return {unpack(k): unpack(v) for k, v in value["dict"]}
        return value

    return {key: unpack(value) for key, value in json.loads(encoded).items()}


def describe(encoded, error=None):
    if encoded is not None:
        return one_line(", ".join(f"{k}={v!r}" for k, v in restore(encoded).items()))
    # Custom objects and data.draw() are not portable. Preserve Hypothesis's
    # own final diagnostic if available, without interpreting it as code.
    notes = getattr(error, "__notes__", ())
    if notes:
        return one_line(" ".join(note for note in notes if isinstance(note, str))) or "unavailable"
    return "input unavailable (see pytest.log)"


def drawing(frame):
    module = frame.f_globals.get("__name__", "")
    return module.startswith(("hypothesis.strategies.", "hypothesis.internal.conjecture."))


def explicit_example():
    """Identify an actual, non-xfailed explicit call, never a shrink attempt."""
    # Hypothesis can coalesce failures from the same source line or discard
    # earlier errors on skip. Consult the executing example before it does so.
    # A changed executor must not turn a random hit into verified replay.
    frame = sys._getframe(1)
    while frame is not None:
        if (frame.f_code.co_name == "execute_explicit_examples"
                and frame.f_globals.get("__name__") == "hypothesis.core"):
            example = frame.f_locals.get("example")
            return example is not None and getattr(example, "raises", None) is None
        frame = frame.f_back
    return False


class Sample:
    def __init__(self, arguments):
        self.arguments = snapshot(arguments)
        self.observed = False


class Property:
    """Count normal returns separately from discards, errors and final failures."""

    @classmethod
    def collect(cls, item, recheck):
        marks = list(item.iter_markers("probe_example"))
        obj = getattr(item, "obj", None)
        if not (getattr(obj, "is_hypothesis_test", False)
                and hasattr(getattr(obj, "hypothesis", None), "inner_test")):
            if marks:
                raise pytest.UsageError(f"{item.nodeid}: probe_example requires @given")
            return None
        prop = cls(item, recheck)
        if marks:
            handle = prop.function.hypothesis
            parameters = inspect.signature(handle.inner_test).parameters
            generated = parameters.keys() - prop.external
            if any(p.kind == p.VAR_KEYWORD for p in parameters.values()):
                # A **kwargs signature alone cannot identify the strategy keys.
                keys = getattr(handle, "_given_kwargs", None)
                if not isinstance(keys, dict):
                    raise pytest.UsageError(
                        f"{item.nodeid}: probe_example needs named generated parameters")
                generated = keys.keys()
            for mark in marks:
                if (len(mark.args) != 1 or not isinstance(mark.args[0], str)
                        or not mark.args[0].strip() or not mark.args[0].isprintable()
                        or mark.args[0] in prop.required):
                    raise pytest.UsageError(f"{item.nodeid}: probe_example needs a unique name")
                label = mark.args[0]
                encoded = encode(snapshot(mark.kwargs))
                if mark.kwargs.keys() != generated or encoded is None:
                    raise pytest.UsageError(
                        f"{item.nodeid}: probe_example {label!r} requires portable values "
                        f"for all generated arguments {sorted(generated)}")
                prop.required[label] = encoded
        return prop

    def __init__(self, item, recheck):
        self.function = getattr(item.obj, "__func__", item.obj)
        self.external = {k for k, p in inspect.signature(self.function).parameters.items()
                         if p.kind != p.VAR_KEYWORD}
        self.body = None
        self.explicit_errors = []
        self.explicit_failures = set()
        self.required = {}
        self.recheck = recheck
        self.checked = 0
        self.unchecked = 0
        self.first_unchecked = None
        self.verified = set()
        self.failures = {}
        self.interrupted_check = False
        self.active = None
        self.pass_hooks = None

    def configure_hooks(self, item, collector):
        # pytest normally formats every passing comparison before invoking us.
        # After the first business check, only failures matter for this sample.
        # Never suspend the hook when another plugin also subscribes.
        hooks = item.ihook.pytest_assertion_pass.get_hookimpls()
        if len(hooks) == 1 and hooks[0].plugin is collector:
            util = sys.modules.get("_pytest.assertion.util")
            if getattr(util, "_assertion_pass", None) is not None:
                self.pass_hooks = util

    def passed(self):
        self.active.observed = True
        if self.pass_hooks is not None:
            self.pass_hooks._assertion_pass = None

    def final_sample(self, frame):
        # For generated inputs take only the final traceback. A failed shrink
        # attempt must not turn a property into a reached requirement.
        sample = frame.f_locals.get("sample")
        if sample is not None and sample.observed:
            self.interrupted_check = True
        return sample

    @contextmanager
    def sample(self, kwargs):
        sample = Sample({k: v for k, v in kwargs.items() if k not in self.external})
        self.active = sample
        if self.pass_hooks is not None:
            original = self.pass_hooks._assertion_pass
        try:
            yield sample
        except BaseException as error:
            if self.has_explicit and explicit_example():
                self.explicit_errors.append((sample, error))
            raise
        else:
            # assume(False) and other discarded examples unwind past this point.
            if sample.observed:
                self.checked += 1
                if len(self.verified) < len(self.requested):
                    encoded = encode(sample.arguments)
                    if encoded in self.requested and explicit_example():
                        self.verified.add(encoded)
            else:
                self.unchecked += 1
                if self.first_unchecked is None:
                    self.first_unchecked = describe(encode(sample.arguments))
        finally:
            self.active = None
            if self.pass_hooks is not None:
                self.pass_hooks._assertion_pass = original

    @contextmanager
    def observe(self, item, collector):
        """Use Hypothesis's test-runner extension point and restore it per node."""
        self.configure_hooks(item, collector)
        self.requested = self.recheck.union(self.required.values())
        handle = self.function.hypothesis
        test = handle.inner_test
        if inspect.iscoroutinefunction(test):
            @wraps(test)
            async def measured(*args, **kwargs):
                __tracebackhide__ = True
                with self.sample(kwargs) as sample:
                    return await test(*args, **kwargs)
        else:
            @wraps(test)
            def measured(*args, **kwargs):
                __tracebackhide__ = True
                with self.sample(kwargs) as sample:
                    return test(*args, **kwargs)

        self.body = measured.__code__
        handle.inner_test = measured
        original = getattr(self.function, "hypothesis_explicit_examples", None)
        self.has_explicit = bool(original or self.requested)
        try:
            if self.requested:
                from hypothesis import example
                # Parametrized nodes share a function. Do not leak an addition
                # to another node or force-enable a phase the author disabled.
                self.function.hypothesis_explicit_examples = list(original or ())
                for encoded in sorted(self.requested):
                    example(**restore(encoded))(self.function)
            yield
        finally:
            handle.inner_test = test
            if self.requested:
                if original is None:
                    del self.function.hypothesis_explicit_examples
                else:
                    self.function.hypothesis_explicit_examples = original

    def failure(self, sample, error):
        encoded = encode(sample.arguments)
        try:
            assertion = one_line(str(error))
        except Exception:
            assertion = ""
        self.failures[(describe(encoded, error), assertion or type(error).__name__, encoded)] = None

    def examples(self):
        for label, encoded in sorted(self.required.items()):
            status = ("fail" if encoded in self.explicit_failures else
                      "pass" if encoded in self.verified else "missing")
            yield label, encoded, status

    def write(self, props, failed):
        summary = ET.SubElement(props, "property", name="qualityprobe.property",
                                value=str(self.checked), unchecked=str(self.unchecked))
        if self.first_unchecked is not None:
            summary.set("first_unchecked", self.first_unchecked)
        for label, encoded, status in self.examples():
            ET.SubElement(props, "property", name="qualityprobe.example", value=label,
                          input=describe(encoded), status=status)
        if failed:
            for text, assertion, encoded in self.failures:
                row = ET.SubElement(props, "property", name="qualityprobe.counterexample",
                                    value=text, assertion=assertion)
                if encoded is not None:
                    row.set("arguments", encoded)
                print(f"Counterexample: {text} | {assertion}")
        for encoded in sorted(self.verified & self.recheck):
            ET.SubElement(props, "property", name="qualityprobe.rechecked", value=encoded)
