# 复用原生测试报告

项目用原有框架运行测试，在具名 testcase 上关联一个 `spec_id`。同一场景验证独立行为时，在测试框架里产生分别具名、各自有断言结果的 testcase。默认模式遇到一个结果绑定不同编号会给出用例名并返回 2。一个原生用例同时断言多条规格时可使用共享绑定。包内 CLI 直接解析 UTF-8 XML。仅导入原生报告时无需 Python。框架生成的 XML 可按[Java、GoogleTest、Rust、Node.js 接入配方](native-frameworks.md)绑定规格；GoConvey 的逐块结果按 [Go 配方](go-test.md)转换。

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

## 一个原生用例验证多条规格

同一个 GetSandbox 测试断言状态码、超时和网络配置时，在原有 testcase 内写入三个属性。套件的 `tests` 和 `qualityprobe.collected` 都只计这一个用例。

```xml
<testcase name="TestE2bGetSandbox/成功获取sandbox返回200">
  <properties>
    <property name="spec_id" value="STATUS"/>
    <property name="spec_id" value="TIMEOUT"/>
    <property name="spec_id" value="NETWORK"/>
  </properties>
</testcase>
```

将该 testcase 放入带有收集数量和版本的 suite，用以下命令导入。三条规格引用同一个用例。用例通过时三项均通过，出现 `<failure/>` 时三项均失败。离线复核从归档读取绑定模式。

```sh
"$probe" verify --binding shared --design "$design" --junit report.xml --revision "$build_id"
```
