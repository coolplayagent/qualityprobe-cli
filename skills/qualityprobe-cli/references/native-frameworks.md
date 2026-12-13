# Import named tests from Java, GoogleTest, Rust, and Node.js

Generate JUnit XML in the project's normal test job. Use the bundled [bind_junit.py](bind_junit.py) to check the pre-run inventory and attach the revision and requirement IDs, then run the CLI. The binding step uses the Python 3.9+ standard library. Set `revision` to the build that ran the tests. Use a fresh report directory for each job.

## Generate a framework report

| Framework | How to produce XML | Case identity and selection |
|---|---|---|
| Java / JUnit Jupiter | Set `junit` to the JUnit Platform Console Standalone JAR and `classes` to the compiled test directory. Run `java -jar "$junit" execute --class-path "$classes" --scan-class-path --include-engine junit-jupiter --reports-dir "$artifacts/java"` and read `TEST-junit-jupiter.xml`. | Use the legacy JUnit XML `classname` and `name`. Method names may include `()`. List the selected classes, methods, and parameterized invocations. |
| C++ / GoogleTest | Use `./unit_tests --gtest_list_tests` with the same filters, then run `./unit_tests --gtest_output="xml:$artifacts/gtest.xml"`. | The suite is the `classname` and the test is the `name`. Keep listed disabled cases and parameter suffixes. Neither a disabled case nor a runtime skip provides a passing result. |
| Rust / cargo-nextest | Put the JUnit settings below in `.config/nextest.toml`. Check the selection with `cargo nextest list --profile ci --message-format json`, then run `cargo nextest run --profile ci --no-fail-fast`. With the default target directory, read `target/nextest/ci/report.xml`. | Use the nextest binary ID and the test name with its module path. Match the packages, features, filters, and ignored-test options to the instances this run will report. |
| Node.js / Jest | Use the project's Jest and jest-junit installations. Run `JEST_JUNIT_OUTPUT_FILE="$artifacts/jest.xml" JEST_JUNIT_REPORT_TEST_SUITE_ERRORS=true npx --no-install jest --runInBand --reporters=default --reporters=jest-junit`. | With Jest 30.5.2, use `jest --collectTests --runInBand --json` for discovery. Derive the inventory from the files, `describe` blocks, and test names. Preserve both names produced by reporter templates. For collisions across files, include `{filepath}` and `{classname}` in `JEST_JUNIT_CLASSNAME` and update the inventory accordingly. |

```toml
[profile.ci.junit]
path = "report.xml"
```

These XML formats were checked with JUnit Platform 1.11.4 using Jupiter, GoogleTest 1.17.0, cargo-nextest 0.9.152, and Jest 30.5.2 with jest-junit 16.0.0.

A command can exit nonzero on a failed assertion and still produce a complete report. Resolve collection or build errors, interrupted jobs, and missing dependencies first. Keep skipped cases in the inventory. Retain the requirement ID in the design if the framework never ran or reported its tests. Without other evidence it remains `MISSING`. This recipe uses final named outcomes. Check that retry extensions or JUnit Platform event streams provide equivalent results and collection scope before adapting them.

## Prepare the inventory before execution

Save a UTF-8 `plan.tsv` in this feature's artifact directory. Each row contains `classname`, `name`, and zero or more requirement IDs, separated by tabs, without a header. Keep the leading tab for an empty classname. List every reported case once, even if it contains several assertions. An unbound case has only the first two fields.

This GoogleTest example includes a disabled case in the expected count.

```tsv
AdapterTest	ArithmeticPasses	CALC-01
AdapterTest	AssertionFails	CALC-02
AdapterTest	MissingDependency	CALC-03
AdapterTest	DISABLED_Quarantined
```

Obtain expected identities from test source, framework discovery, or the build's CI inventory. If filters omit cases, investigate and restore them. Never trim the plan after the run to fit the output. Give JUnit parameterized tests and dynamic Jest cases stable, predictable parameter or instance identifiers.

The classname and test name together identify a case. If two different pairs would look identical when joined, the CLI displays both fields separately so you can find the originals.

## Bind, verify, and replay

Set `report` to the framework report and `skill` to the unpacked skill directory. First export the current design to `$artifacts/specs.tsv`. For multiple shards, pass all XML paths to the same binding command with one complete inventory. Keep the original reports and write the bound XML to a separate file.

```sh
python3 "$skill/references/bind_junit.py" "$report" \
    --plan "$artifacts/plan.tsv" --revision "$revision" --out "$artifacts/bound.xml" || exit $?
status=0
"$probe" verify --artifacts "$artifacts" --design "$design" \
    --junit "$artifacts/bound.xml" --revision "$revision" || status=$?
test "$status" -le 1 || exit "$status"
"$probe" coverage --artifacts "$artifacts" --design "$design"
```

Use an exclusive artifact directory for this example. For concurrent jobs, [replay the fixed index](../SKILL.md#run-acceptance-in-a-consumer-project). The binder checks case identities. Missing, extra, or duplicate cases and reports that already contain acceptance metadata trigger exit 2 and preserve the previous output. Failures, errors, and skips are archived with the report. The CLI checks suite counts, revision, and bound requirements during `verify`. Use `coverage` for offline replay. When one case asserts several requirements, add [`--binding shared`](native-junit.md#one-native-case-checks-multiple-requirements) to `verify`.
