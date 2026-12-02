# 规格与证据审核

## 1 确定设计基线

在权威设计的对应 Markdown 章节放置 `<!-- qualityprobe:requirements -->`，下一段紧跟表格。表头用 `编号 | 模块 | 功能描述` 或 `ID | Module | Description`。按可独立验收的行为分配全局唯一的编号。其他说明和示例可照常写在表格外。[本项目的设计基线](specs/qualityprobe.spec.md)

`qualityprobe-cli specs export DESIGN` 从 Markdown 生成 UTF-8 TSV。`DESIGN` 为目录时按相对路径排序并递归读取所有 `*.spec.md`；传文件时只核对该文档。`qualityprobe-cli specs check DESIGN SPECS.tsv` 按 ID 检查整个基线，报告丢失、多余、重复和字段变化。`verify` 和新版 `coverage` 会自动执行同一校对。`--design` 省略时，从清单所在目录查找设计。审批时固定源目录及版本，将批准的设计和测试计划纳入版本控制。

设计评审要逐段检查正文中承诺的行为是否已经编号，再核对测试能否区分正确和错误实现。CLI 对已声明需求表、记录和测试日志做确定性核对；遗漏在自由文本中的隐含要求需要人工判断。

## 2 审核哪些字段

| 文件 | 每行字段，按顺序 | 核对方式 |
|---|---|---|
| `specs.tsv` | `spec_id, source_doc, section, module, description` | 文档为相对设计根目录的路径，章节为完整标题路径。编号、模块和功能描述由需求表提供。 |
| `evidence.tsv` | `spec_id, source_doc, section, module, description, method, target, assertion, result, log` | 前五项逐字段匹配设计，其后是执行时扫描到的绑定。日志路径相对证据文件，CLI 重新读取测试名、用例数量及退出状态核对结果。 |

绑定不单独成文件。测试函数上的 `#[qualityprobe::spec("编号", method)]` 是唯一来源：`verify` 扫描源码得到绑定并执行，`coverage` 从 `evidence.tsv` 还原绑定并复核日志。实际文件以制表符分列，使用区分大小写的英文表头。接受 CRLF 和空行。空字段、行内控制字符、未知编号或方法均返回输入错误。

## 3 运行与复核

```sh
qualityprobe-cli specs export docs/specs --output .ai/specs.tsv
qualityprobe-cli specs check docs/specs .ai/specs.tsv
qualityprobe-cli verify --design docs/specs
qualityprobe-cli coverage --design docs/specs
```

在消费项目根目录运行以上命令，将 `docs/specs` 换成实际设计源。`--output` 自动创建父目录，成功导出后原子替换清单。`verify` 默认扫描项目根目录下的 `.rs` 文件，`--sources DIR` 可改为其他目录，`--target LABEL` 可为所有未声明 `target = "..."` 的测试指定同一个 Bazel 标签。扫描跳过点开头的目录、`target`、`bazel-*`、`node_modules`、`__pycache__`、`build`、`dist`、`out` 等各语言的构建产物目录。项目模式每次完整运行原子更新 `.ai/evidence.tsv` 并保留 `.ai/runs/<批次>/`。日志路径从所读证据文件的目录解析。执行错误时旧证据仍归上次完整运行。

`verify` 对每个唯一的目标和用例名调用 `bazel test`，使用精确过滤、单次尝试及实际执行。可用 `QUALITYPROBE_BAZEL` 指定 Bazel 或 Bazelisk 的可执行文件。支持 Rust 标准 libtest 输出。若工具无法启动、构建失败或输出无法识别，命令返回 2。完整采集后才发布 `evidence.tsv`。失败用例的输出包含断言诊断，proptest 找到的缩减输入保存在对应日志中。

`coverage` 从 `evidence.tsv` 还原绑定并复核日志。规格至少绑定一项测试且全部断言通过才计入分子。任一断言失败即 `FAIL`；没有绑定、忽略、用例名未匹配或证据缺行均为 `MISSING`。同一条目可同时展示通过和缺失的断言。全部通过返回 0，失败或缺失返回 1，输入错误返回 2。报告显示实际使用的设计位置，日志路径相对证据目录。复核结果依赖提交审核的日志来源。

## 4 旧版输入

`coverage SPECS.tsv EVIDENCE.tsv` 继续接受两列无表头清单（编号、描述）及三列无表头证据（编号、断言、`pass` 或 `fail`）。它按手工记录汇总，输出中标明 `legacy TSV`。指定 `--design` 或 `--plan` 时要求使用新版可溯源格式。
