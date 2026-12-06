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
