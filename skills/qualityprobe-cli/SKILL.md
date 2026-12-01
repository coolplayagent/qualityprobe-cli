---
name: qualityprobe-cli
description: 在开发阶段从功能设计 spec 派生验收条款，指导 LLM 编写固定示例、属性或集成测试，运行 Rust 测试并按原文章节复核覆盖、失败反例与缺失证据。
---

# Qualityprobe CLI

每条验收规格写成可以从外部观察的业务结果，让需求方可以据此判断实现。把独立的预期分开编号。若自然语言有两种合理解释，先给一个能区分它们的例子，等待需求方确认。

## 从设计到断言

在设计文档对应章节放置需求表，字段为「编号、模块、功能描述」。将 `<!-- qualityprobe:requirements -->` 单独写在表格前一段。目录模式递归读取所有 `*.spec.md`，也可指定单个 Markdown 文件。格式见[示例设计](examples/design/coverage.spec.md)。

从已确认的设计生成 `specs.tsv`。先复核原文中的前置条件、边界和异常是否已进入需求表。CLI 逐字段校对表内条目；自然语言约束的完备性由需求评审确认。修改原始设计后再生成清单。

| 方法 | 选择与写法 |
|---|---|
| `example` | 有已知输入和具体结果时走真实入口，比较完整输出。覆盖示例应同时检查分数、缺失项及退出码。 |
| `property` | 为一类输入写出依据规格可独立判断的性质。用 proptest 生成合法数据及刻意选择的边界，如重复和重排证据后完整报告相等。保留失败日志中的缩减反例。 |
| `integration` | 对跨模块的流程从用户入口执行，核对最终状态。例如解压发布包、运行 CLI，再检查逐项结果。 |

编写生成器、选择独立预期或复核跨模块边界时，参见[测试设计与反例示例](references/test-design.md)。

用四列 `plan.tsv` 将规格编号、方法、具体 Bazel 测试目标和完整 Rust 用例名关联起来。一条规格可绑定多个必需测试；共享用例可以绑定多条规格。测试数据、预期值和断言名称必须与规格内容相符。多 agent 协作时，可由一个 agent 从原文设计用例，另一个检查断言与执行证据是否足以支撑结论。

## 运行与复核

从消费项目的根目录运行。`probe` 指向已安装的二进制，`design` 指向原始设计目录。这里采用 Linux x86_64 GNU，glibc 2.34 或更新版本。

```sh
probe=/path/to/qualityprobe-cli/bin/qualityprobe-cli
design=docs/specs
"$probe" specs export "$design" > specs.tsv
"$probe" specs check "$design" specs.tsv
"$probe" verify specs.tsv plan.tsv --design "$design" --run-dir run-001
"$probe" coverage specs.tsv run-001/evidence.tsv --design "$design" --plan plan.tsv
```

`verify` 需要项目正常使用的 Bazel 和采用 Rust libtest 的测试目标。它逐个运行精确命名的用例，生成计划快照、逐项证据与原始测试输出。选择新的运行目录以保留历史记录。`coverage` 读取设计、计划和日志，可在没有 Bazel 的机器上复核。每条记录可按文档、章节、编号、模块、功能描述定位，再沿测试名和日志路径查看依据。

在解压后的 skill 目录直接运行以下命令可复核随包样本。A 有真实属性测试记录，B 在计划中尚无证据，预期 `Coverage: 1/2`、`MISSING B`、退出码 1。

```sh
./bin/qualityprobe-cli coverage examples/specs.tsv examples/evidence.tsv
```

全部覆盖返回 0，存在失败或缺失返回 1，输入漂移、日志不符或工具错误返回 2。失败优先于缺失。汇报时同时给出分数、失败或缺失的编号、对应章节与日志。旧版手工 TSV 仍可用于简单汇总。
