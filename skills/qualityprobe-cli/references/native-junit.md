# 复用原生测试报告

项目用原有框架运行测试，在具名 testcase 上关联一个 `spec_id`。同一场景验证独立行为时，在测试框架里产生分别具名、各自有断言结果的 testcase。默认模式遇到一个结果绑定不同编号会给出用例名并返回 2。迁移期可用 `verify --binding shared` 复现旧版计分。包内 CLI 直接解析 UTF-8 XML。仅导入原生报告时无需 Python。

```sh
"$probe" verify --design "$design" --junit report.xml --revision "$build_id"
```

`--revision` 来自本次实际部署或构建的版本标识。生成报告的测试任务在 suite 上记录同一标识，并记录**执行前完整收集的用例数**（包含未绑定和跳过的用例）。从受信任的完整 CI 任务取得这两个值。复核能检查报告自洽、版本匹配和归档完整性，报告提供方对其记录的构建及收集范围负责。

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

可在外层 suite 或各子 suite 写收集数量和版本。若原生框架只生成 XML 而不支持 suite 属性，由 CI 把独立采集的数量与被测版本写入。缺少收集记录时保留未验证状态。不要从事后 XML 行数回填预期数量。

`--junit` 可重复。默认 Python 验收目录存在时，两种来源共同计入同一批。case 的 `failure` 表示业务断言失败，`error` 表示执行异常，`skipped` 表示跳过。明确声明零个断言的成功用例按缺少验证处理。未绑定用例参与完整性计数。只有带正式规格编号的用例参与覆盖统计。
