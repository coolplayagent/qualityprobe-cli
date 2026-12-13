# Import a native test report

Run the project's tests in their own framework. Bind a named testcase to one `spec_id`. When a scenario has independently testable outcomes, emit separate named cases with individual assertions. By default, a result bound to different IDs triggers a diagnostic naming the case and exit 2. Use [shared bindings](#one-native-case-checks-multiple-requirements) when one native test actually asserts several requirements.

The packaged CLI reads UTF-8 XML directly. Native import alone needs no Python. See the [Java, GoogleTest, Rust, and Node.js recipes](native-frameworks.md) for existing XML or the [Go and GoConvey recipe](go-test.md) for individual blocks.

```sh
"$probe" verify --design "$design" --junit report.xml --revision "$build_id"
```

Set `--revision` to the build or deployment under test. The reporting job must record that same identifier and the **full count collected before execution** on the suite, including skipped and unbound tests. Obtain both from a trusted, complete CI job. The CLI checks internal consistency, the revision match, and archive integrity. The producer is responsible for the accuracy of the build and collection records.

```xml
<testsuite name="ledger" tests="1" failures="0" errors="0" skipped="0">
  <properties>
    <property name="qualityprobe.revision" value="build-420"/>
    <property name="qualityprobe.collected" value="1"/>
  </properties>
  <testcase classname="refund" name="refuses_excess_amount">
    <properties><property name="spec_id" value="REFUND-02"/></properties>
  </testcase>
</testsuite>
```

Put the count and revision on the enclosing suite or on each child suite. If the framework cannot write suite properties, use CI to attach the independently collected count and build. When the collection record is missing, report the gap. Never infer the expected count from the finished XML.

Repeat `--junit` for multiple files. If the default Python acceptance directory exists, both sources contribute to the same batch. A `failure` records a failed business assertion, an `error` records an execution problem, and `skipped` records a skip. A successful case that explicitly declares zero assertions counts as missing verification. Unbound tests contribute to the completeness check. Only tests bound to confirmed requirements contribute to coverage.

On direct import, a testcase with a `result` attribute and no outcome child must specify `completed`, `pass`, `passed`, `success`, or `successful`, ignoring ASCII case. A standalone `skipped`, `suppressed`, `failed`, or any other ambiguous value yields exit 2 and leaves the previous index intact. Check the source report for truncation and supply outcome elements according to the framework's actual semantics. The [binding recipe](native-frameworks.md) handles disabled GoogleTest cases.

The suite count checks the consistency of a single report. A [required case plan](case-plan.md) can also identify missing shards and substituted cases across reports. The collection list used by the binding script and the cross-run plan used by `verify --case-plan` have different column formats.

## One native case checks multiple requirements

When a GetSandbox test asserts the response status, timeout, and network configuration together, put all three properties on the original case. Count it once in both `tests` and `qualityprobe.collected`.

```xml
<testcase name="TestE2bGetSandbox/returns_200_with_expected_configuration">
  <properties>
    <property name="spec_id" value="STATUS"/>
    <property name="spec_id" value="TIMEOUT"/>
    <property name="spec_id" value="NETWORK"/>
  </properties>
</testcase>
```

Place this case in a suite with the collection count and revision. All three IDs share the outcome. A pass satisfies all three, and a `<failure/>` fails all three. Offline replay reads the binding mode from the archive.

```sh
"$probe" verify --binding shared --design "$design" --junit report.xml --revision "$build_id"
```
