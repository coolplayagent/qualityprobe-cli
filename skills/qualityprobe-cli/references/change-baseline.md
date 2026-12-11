# 从一次导出修复补建需求表

假设项目只有一段存量设计。`docs/export.md` 的「空结果」约定导出空列表时输出表头。工单 #42 要求修复导出命令吞掉写入错误的问题，明确规定写入失败时返回非零。此次 `cli/export.py` 修改了共用写入入口，还把行尾从 LF 改成 CRLF。设计和工单都没有约定行尾。

在 `.ai/qualityprobe/design/export.spec.md` 写入以下派生表。表头行为仍需验收，行尾变化则需要产品方裁决。若设计明确要求 LF，就复用那条正式规格，即使当前实现输出 CRLF。

~~~markdown
# 导出命令

## 空结果
EXP-01 依据 docs/export.md「空结果」。本次修改涉及 cli/export.py 的 write_rows。

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| EXP-01 | 导出 | 导出空列表时输出表头。 |

## 写入失败
EXP-02 依据工单 #42「写入失败」。变更入口为 cli/export.py 的 export。

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| EXP-02 | 导出 | 目标文件写入失败时，导出命令返回非零。 |

## 行尾约定
EXP-03-Q 来自 cli/export.py 的 write_rows 差异。对同一行比较输出字节即可区分 LF 与 CRLF。调用方是否要求特定行尾？

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| EXP-03-Q | 导出 | 导出一行时使用【待定：调用方要求的行尾】。 |
~~~

按[消费项目验收步骤](../SKILL.md#在消费项目中验收)导出并校验这三行。若此批只有写入失败的通过证据，EXP-01 为 MISSING、EXP-02 为 PASS、EXP-03-Q 为 PENDING，Coverage 与 Reach 均为 1/2。

## 修复前后分别要看到什么

设计时把本次证据要求写在派生表前的普通 Markdown 中。修复项来自已确认的缺陷预期，保留项来自变更会经过的既有契约。对同一次修复，两类可以并存。逐项给出触发条件、真实观察入口和两版预期，沿用正式规格编号。

| 编号 | 用途 | 输入及观察点 | 修复前 → 修复后 |
|---|---|---|---|
| EXP-02 | 修复项 | 通过导出命令触发写入错误，读取进程退出码 | 错误地返回 0 → 返回非零 |
| EXP-01 | 保留项 | 从同一导出入口导出空列表，读取输出首行 | 输出表头 → 仍输出相同表头 |
| EXP-03-Q | 待裁决 | 行尾字节有差异，现有来源未约定预期 | 保留问题，待确认后再绑定断言 |

把两条具名断言放在同一个自包含的测试文件，各自绑定对应规格。测试从 `QUALITYPROBE_TARGET` 调用实际构建产物；两版使用相同依赖、输入和初始状态。设 `before_target`、`after_target` 为两个本地构建产物的路径。运行 [历史缺陷对照](historical-defects.md)，用 `--preserve` 指定保留项。多个保留项可重复给出该选项。

```sh
artifacts=.ai/qualityprobe
"$probe" challenge EXP-02 "$artifacts/design" "$artifacts/tests/test_export.py" \
    "$before_target" "$after_target" --preserve EXP-01 --artifacts "$artifacts"
```

CLI 将测试文件冻结后在两侧各运行一批，并打印两侧归档路径。EXP-02 旧版业务断言失败且新版相同用例通过时显示 `DISTINGUISHED`。EXP-01 相同具名用例在两侧全部通过时显示 `PRESERVED`。若它在新版失败，报告同时显示 EXP-02 的修复和 EXP-01 的回归，退出 1。两侧均通过的修复项需要回查输入和断言。保留项旧版未通过时记录已有偏差；跳过、缺测、执行异常或用例集合发生变化时，按两侧状态及证据定位原因。缺少可运行版本时，明确记录缺哪一侧。原生框架可分别导入与两版构建标识匹配的 JUnit 报告并按上述口径对照。

区分真实修复前后构建与人为构造的错误实现。报告分别列出真实缺陷对照、合成实验及其未判定项；双版本对照的实验结果单列。当前版本的 Coverage / Reach 仍按该版本正式验收批次统计。
