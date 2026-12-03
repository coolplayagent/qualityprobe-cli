# 从 Java、GoogleTest、Rust 和 Node.js 导入具名测试结果

在消费项目原有的测试任务中生成 JUnit XML，用随包的 `bind_junit.py` 核对执行前的清单并补上版本和规格编号，再交给 CLI 验收。绑定步骤只需 Python 3.9+ 标准库。被测版本 `revision` 取自执行这些测试的构建；每次使用该次任务新建的报告目录。

## 生成框架报告

| 项目 | 执行入口 | 用例身份及收集范围 |
|---|---|---|
| Java / JUnit Jupiter | 设 `junit` 为 JUnit Platform Console Standalone JAR，`classes` 为编译好的测试类目录。运行 `java -jar "$junit" execute --class-path "$classes" --scan-class-path --include-engine junit-jupiter --reports-dir "$artifacts/java"`，读取 `TEST-junit-jupiter.xml`。 | 使用传统 JUnit XML 的 `classname` 和 `name`，方法名可能带 `()`。按本次选择的类、方法及参数化调用准备清单。 |
| C++ / GoogleTest | 先用相同筛选条件执行 `./unit_tests --gtest_list_tests`，再运行 `./unit_tests --gtest_output="xml:$artifacts/gtest.xml"`。 | 测试套件名对应 `classname`，测试名对应 `name`。保留输出中列入的禁用用例及参数化后缀；禁用和运行时跳过均为缺少验收结论。 |
| Rust / cargo-nextest | 在 `.config/nextest.toml` 中配置下方的 JUnit 输出，用 `cargo nextest list --profile ci --message-format json` 核对本次选中的用例，再运行 `cargo nextest run --profile ci --no-fail-fast`。默认目标目录下的报告是 `target/nextest/ci/report.xml`。 | 使用 nextest 测试二进制 ID 及含模块路径的测试名。按相同的包、特性、筛选及 ignored 选项选择会写入本批报告的实例。 |
| Node.js / Jest | 使用项目内已安装的 Jest 和 jest-junit，运行 `JEST_JUNIT_OUTPUT_FILE="$artifacts/jest.xml" JEST_JUNIT_REPORT_TEST_SUITE_ERRORS=true npx --no-install jest --runInBand --reporters=default --reporters=jest-junit`。 | Jest 30.5.2 可用 `jest --collectTests --runInBand --json` 取得用例清单。按测试文件、`describe` 和测试名称准备清单，保留 reporter 模板生成的两个名字。多文件出现重名时可将 `JEST_JUNIT_CLASSNAME` 设为包含 `{filepath}` 和 `{classname}` 的模板，并同步清单。 |

```toml
[profile.ci.junit]
path = "report.xml"
```

已用 JUnit Platform 1.11.4 的 Jupiter 引擎、GoogleTest 1.17.0、cargo-nextest 0.9.152、Jest 30.5.2 搭配 jest-junit 16.0.0 验证上述 XML 形态。

断言失败时测试命令可以返回非零；完整写出的报告仍可导入。收集失败、任务中止、构建失败或依赖未就绪时，请先处理执行错误。跳过的用例保留在清单中。对框架根本未执行也未写入报告的规格，保留设计编号，验收时显示 `MISSING`。本配方使用最终具名结果；带重试扩展、JUnit 平台事件流等其他格式应先确认能提供同样的结果与收集范围。

## 在执行前准备清单

在本次 FE 的产物目录准备 UTF-8 的 `plan.tsv`，每行依次写 `classname`、`name`、零个或多个规格编号，以制表符分隔，无表头。类名为空时保留开头的制表符。每个报告用例写一行，未绑定的用例只写前两列。同一个用例的多条断言计一个用例。

例如下面是一批 GoogleTest 用例的清单，最后一条禁用用例仍参与收集数量校验。

```tsv
AdapterTest	ArithmeticPasses	CALC-01
AdapterTest	AssertionFails	CALC-02
AdapterTest	MissingDependency	CALC-03
AdapterTest	DISABLED_Quarantined
```

从测试源码、框架发现结果或该构建的 CI 收集清单确定预期身份。若本次测试被过滤，少执行的用例不能用事后修改清单的方式补齐。对 JUnit 参数化测试或 Jest 动态命名，用例名应包含稳定、可预期的参数或实例编号。

类名和用例名共同确定身份。若同一报告中有两对不同的字段拼接后相同，CLI 会分别展示两个字段，便于从报告回查原用例。

## 绑定、验收、复核

将 `report` 指向上表的原生报告，`skill` 指向解压的 skill 目录。执行前已从本次设计导出了 `$artifacts/specs.tsv`。多个 XML 分片可在同一绑定命令中依次传入；准备一份覆盖这些分片的完整清单。保留原始报告，将绑定结果写入单独的文件。

```sh
python3 "$skill/references/bind_junit.py" "$report" \
    --plan "$artifacts/plan.tsv" --revision "$revision" --out "$artifacts/bound.xml" || exit $?
"$probe" verify --artifacts "$artifacts" --design "$design" \
    --junit "$artifacts/bound.xml" --revision "$revision"
"$probe" coverage --artifacts "$artifacts" --design "$design"
```

绑定工具核对每个用例的身份，缺失、多余、重名或输入已经带有验收回执时返回 2，并保留上次输出。框架的失败、异常及跳过结果随报告归档。CLI 在 `verify` 时核对 suite 的计数、revision 和绑定的规格，`coverage` 可离线复核。一个用例验证多条规格时，在 `verify` 命令上加 `--binding shared`。[共享绑定示例](native-junit.md)
