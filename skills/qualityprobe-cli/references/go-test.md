# 把 go test 和 GoConvey 结果导入验收批次

随包的 [go_test_junit.py](go_test_junit.py) 使用 Python 3.9+ 标准库转换 Go 的 JSON 事件流。普通 Go 测试按 `Test` 的终态生成具名用例。GoConvey 使用其 JSON reporter（已验 GoConvey v1.8.1），在 `Output` 事件中写出各 Convey 的标题、深度和断言。转换器按包和测试名拼回输出，去除 ANSI 颜色码，以 reporter 的 OPEN-JSON 和 CLOSE-JSON 行划分块。同名子块用完整父路径区分。

## 先列出本次应收集的用例

在 FE 的验收目录保存 UTF-8 `go-plan.tsv`。依据测试源码和选中的包、`-run` 范围列清单，每行依次写 Go 包导入路径、完整用例名、零个或多个规格编号，用制表符分隔。未绑定的用例只写前两列。以下为示例。

```tsv
example.test/pause	TestPause/暂停沙箱/保留超时	PAUSE-05
example.test/pause	TestPause/暂停沙箱/跨 owner	PAUSE-06
example.test/pause	TestPause/暂停沙箱/等待环境
example.test/pause	TestNative
```

普通 Go 测试和具名子测试各计一行。GoConvey 中有直接断言的 scope 或叶子 scope 各计一行，只组织子块的空父 scope 和外层 Go 测试不另计。块内多个 `So` 共享一份结果。空叶子、跳过和未绑定的用例均计入 `qualityprobe.collected`。该值取自执行前的清单，转换时逐一核对身份；数量相同但名称不同也会报错。

## 在实际被测版本上运行

以下命令从消费项目根目录执行。设 `probe` 为包内 CLI，`skill` 为解压的 skill 目录，`design` 和 `artifacts` 指向本次 FE 的设计和验收目录。示例以干净检出的提交作为构建标识。

```sh
"$probe" specs export "$design" --output "$artifacts/specs.tsv" || exit $?
revision=$(git rev-parse HEAD)
status=0
GOCONVEY_REPORTER=json go test -json -count=1 -parallel=1 -gcflags=all=-l \
    -run 'TestPause|TestNative' ./path/to/pause > "$artifacts/go.jsonl" || status=$?
test "$status" -le 1 || exit "$status"
python3 "$skill/references/go_test_junit.py" "$artifacts/go.jsonl" \
    --plan "$artifacts/go-plan.tsv" --revision "$revision" --out "$artifacts/go.xml" || exit $?
"$probe" verify --design "$design" --artifacts "$artifacts" \
    --junit "$artifacts/go.xml" --revision "$revision"
```

清单中一个用例绑定多个规格时，在 `verify` 命令中加上 `--binding shared`。[原生用例的共享绑定](native-junit.md)

`-count=1` 执行本次测试，`-parallel=1` 避免并发测试同时向 reporter 写入标准输出。gomonkey 修改调用入口时需保留 `-gcflags=all=-l` 以关闭内联。普通 Go 项目可省去这个参数。含私有模块的项目先按仓库 CI 配置 `GOPRIVATE`、`GOPROXY` 内网代理链及凭据。涉及 `seccomponent` 等 Linux + CGO 依赖时，使用对应架构和 C 工具链，提供头文件、链接与运行时所需的 `libsc-secrypto`。只有测试替身时可单独验收替身覆盖的场景，真实 C 库交互保留为缺证据。

GoConvey 的 `Failure` 产生 JUnit `failure`，`Error` 产生 `error`，跳过或无断言的块产生 `skipped`。失败的 Go 测试任务仍可转换完整的逐块结果。构建失败、事件截断、块缺失或不能用块结果解释的 Go 终态会中止转换。保留 JSONL 和清单以定位差异；如只有彩色 story 文本，可按上述命令重跑取得 reporter 记录。普通 Go 测试只有整体终态，应把规格绑定到真正含有相应断言的用例。

## 重放一个带失败块的最小示例

在空目录执行 `go mod init example.test/pause` 和 `go get github.com/smartystreets/goconvey/convey@v1.8.1`，将下面的内容保存为 `pause_test.go`。

```go
package pause

import (
    "testing"
    . "github.com/smartystreets/goconvey/convey"
)

func TestPause(t *testing.T) {
    Convey("暂停沙箱", t, func() {
        Convey("保留超时", func() { So(30, ShouldEqual, 30) })
        Convey("跨 owner", func() { So(403, ShouldEqual, 404) })
        SkipConvey("等待环境", func() { So(true, ShouldBeTrue) })
    })
}

func TestNative(t *testing.T) { t.Log("unbound native case") }
```

保存上文的四行清单，在示例目录运行下面两条命令。第一条应退出 1。转换得到四个 testcase，`TestPause/暂停沙箱/跨 owner` 的 failure 包含实际值 403 和期望值 404，等待环境的块带 skipped 标记。

```sh
GOCONVEY_REPORTER=json go test -json -count=1 -parallel=1 . > go.jsonl
python3 "$skill/references/go_test_junit.py" go.jsonl --plan go-plan.tsv --revision example --out go.xml
```
