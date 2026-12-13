# Import go test and GoConvey results

The bundled [go_test_junit.py](go_test_junit.py) converts a Go JSON event stream with the Python 3.9+ standard library. For ordinary Go tests, it creates one named case per final `Test` result. For GoConvey, select the JSON reporter, tested with GoConvey v1.8.1. It emits each Convey title, depth, and assertions in `Output` events. The converter reassembles output by package and test, strips ANSI color codes, and separates blocks at the reporter's OPEN-JSON and CLOSE-JSON lines. Full parent paths distinguish child blocks with the same name.

## List the expected cases before execution

Save a UTF-8 `go-plan.tsv` in the feature's artifact directory. Use the test source, selected packages, and `-run` filter. Give each row a Go package import path, full case name, and zero or more requirement IDs, separated by tabs. Unbound cases have just the first two fields. Omit the header.

```tsv
example.test/pause	TestPause/Pause sandbox/Keep timeouts	PAUSE-05
example.test/pause	TestPause/Pause sandbox/Different owner	PAUSE-06
example.test/pause	TestPause/Pause sandbox/Waiting for environment
example.test/pause	TestNative
```

Include each ordinary Go test and named subtest. For GoConvey, include every scope with direct assertions and every leaf scope. Omit the outer Go test and parents that only organize child blocks. Multiple `So` assertions in a block share one result. The count in `qualityprobe.collected` comes from this pre-run list and includes empty leaves, skips, and unbound cases. The converter checks each identity, so substituting a name while keeping the count unchanged fails.

## Run on the target build

Start at the consumer project root. Set `probe` to the bundled CLI, `skill` to the unpacked directory, and `design` and `artifacts` to this feature's design and artifact paths. The example uses a clean checkout's commit as the build ID.

```sh
"$probe" specs export "$design" --output "$artifacts/specs.tsv" || exit $?
revision=$(git rev-parse HEAD) || exit $?
status=0
GOCONVEY_REPORTER=json go test -json -count=1 -parallel=1 -gcflags=all=-l \
    -run 'TestPause|TestNative' ./path/to/pause > "$artifacts/go.jsonl" || status=$?
test "$status" -le 1 || exit "$status"
python3 "$skill/references/go_test_junit.py" "$artifacts/go.jsonl" \
    --plan "$artifacts/go-plan.tsv" --revision "$revision" --out "$artifacts/go.xml" || exit $?
"$probe" verify --design "$design" --artifacts "$artifacts" \
    --junit "$artifacts/go.xml" --revision "$revision"
```

For one case that checks several requirements, add [`--binding shared`](native-junit.md#one-native-case-checks-multiple-requirements) to `verify`.

- Use `-count=1` to run the tests afresh and `-parallel=1` to prevent parallel tests from writing to the reporter at once. Keep `-gcflags=all=-l` to disable inlining when gomonkey patches call sites. Ordinary Go projects can omit it.
- For private modules, follow the project's CI configuration for `GOPRIVATE`, internal `GOPROXY` chains, and credentials. Linux and CGO dependencies such as `seccomponent` need the matching architecture and C toolchain, headers, and `libsc-secrypto` for linking and execution. If only a test double is available, identify the scenarios it covers and report the missing evidence for real C library interactions.
- GoConvey `Failure` becomes a JUnit `failure`, `Error` becomes `error`, and skipped or assertion-free blocks become `skipped`. A failed Go task can still provide complete block results. Build failures, truncated streams, missing blocks, or final results inconsistent with the blocks stop conversion.
- Retain the JSONL and plan for diagnosis. If only colored story output exists, rerun with the JSON reporter. Ordinary Go tests expose only the overall case outcome. Bind an ID only if the case contains the relevant assertion.

## Replay a minimal example with a failing block

In a fresh example directory under `.ai/qualityprobe/`, run `go mod init example.test/pause` and `go get github.com/smartystreets/goconvey/convey@v1.8.1`. Save this as `pause_test.go`.

```go
package pause

import (
    "testing"
    . "github.com/smartystreets/goconvey/convey"
)

func TestPause(t *testing.T) {
    Convey("Pause sandbox", t, func() {
        Convey("Keep timeouts", func() { So(30, ShouldEqual, 30) })
        Convey("Different owner", func() { So(403, ShouldEqual, 404) })
        SkipConvey("Waiting for environment", func() { So(true, ShouldBeTrue) })
    })
}

func TestNative(t *testing.T) { t.Log("unbound native case") }
```

Save the four example rows as `go-plan.tsv`. Run both commands in this directory. The first is expected to exit 1. Conversion yields four cases. The failure for `TestPause/Pause sandbox/Different owner` shows actual 403 and expected 404. The block waiting for the environment is marked skipped.

```sh
GOCONVEY_REPORTER=json go test -json -count=1 -parallel=1 . > go.jsonl
python3 "$skill/references/go_test_junit.py" go.jsonl --plan go-plan.tsv --revision example --out go.xml
```
