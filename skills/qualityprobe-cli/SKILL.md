---
name: qualityprobe-cli
description: 在消费项目中定位指定功能的设计 spec、编写验收测试或按设计章节审核漏测、失败和证据漂移时使用。可由设计约束审查 agent 把设计文档梳理成需求表，根据业务行为选择示例、属性或集成测试，通过包内 CLI 将 Markdown 规格关联到具名 Bazel/Rust 用例，在消费项目的 .ai/ 生成可复核的覆盖报告所需证据。
---

# Qualityprobe CLI

每条验收规格写成可以从外部观察的业务结果，让需求方可以据此判断实现。把独立的预期分开编号。若自然语言有两种合理解释，先给一个能区分它们的例子，等待需求方确认。

## 定位指定功能的设计文档

需要找到某个功能的设计原文时，主 agent 用 `spawn_agent` 启动新会话，显式设置 `fork_turns="none"`。消息只包含[设计 spec 定位 agent](agents/design-spec-locator.md) 指引的安装后绝对路径、消费项目根目录和本次功能指引（功能名、需求编号或一句行为描述）。例如「按〈定位指引绝对路径〉查找。项目根目录为〈绝对路径〉，目标功能为〈行为描述〉。」

定位 agent 自主检索项目，向主 agent 返回文档位置。主 agent 将命中的路径、章节和依据一起交给后续分析 agent。若候选指向不同功能，主 agent 根据区分点向用户提一个问题。查无匹配时，向用户说明已查范围和关键词。

## 需求表尚未建立时

设计文档往往只有流程图、字段表和可靠性表格，没有可以直接验收的需求表。把设计文档交给 [设计约束审查 agent](agents/design-constraint-reviewer.md)，它先把这些内容梳理成带标记的需求表并生成 `specs.tsv`，再审查成对定义、终态再处理、周期任务改写和重复触发四类会造成事故的缺口，把缺口作为 `-Q` 后缀的候选行补进同一张表。文档没有给出的数值写成 `【待定】`，由需求方填写，不由 agent 自拟。需求方逐条确认后，候选行转为正式条目。未确认的候选行不绑定测试。

## 从设计到断言

在设计文档对应章节放置需求表，字段为「编号、模块、功能描述」。将 `<!-- qualityprobe:requirements -->` 单独写在表格前一段。目录模式递归读取所有 `*.spec.md`，也可指定单个 Markdown 文件。需求表中的编号在设计基线内保持唯一。

从已确认的设计生成 `specs.tsv`。先复核原文中的前置条件、边界和异常是否已进入需求表。CLI 逐字段校对表内条目；自然语言约束的完备性由需求评审确认。修改原始设计后再生成清单。

| 方法 | 选择与写法 |
|---|---|
| `example` | 有已知输入和具体结果时走真实入口，比较完整输出。覆盖示例应同时检查分数、缺失项及退出码。 |
| `property` | 为一类输入写出依据规格可独立判断的性质。用 proptest 生成合法数据及刻意选择的边界，如重复和重排证据后完整报告相等。保留失败日志中的缩减反例。 |
| `integration` | 对跨模块的流程从用户入口执行，核对最终状态。例如解压发布包、运行 CLI，再检查逐项结果。 |

编写生成器、选择独立预期或复核跨模块边界时，参见[测试设计与反例示例](references/test-design.md)。

用四列 `plan.tsv` 将规格编号、方法、具体 Bazel 测试目标和完整 Rust 用例名关联起来。一条规格可绑定多个必需测试；共享用例可以绑定多条规格。测试数据、预期值和断言名称必须与规格内容相符。多 agent 协作时，设计约束审查 agent 在需求表之前建立清单并找缺口，一个 agent 从原文设计用例，另一个检查断言与执行证据是否足以支撑结论。

## 在消费项目中验收

从待测项目的根目录开始，将 `design` 设为该项目已确认的 Markdown 文件或设计目录。以下命令使用安装包内的 CLI。Linux 与 WSL 可用启动器自动选择 `assets/linux-x86_64/` 或 `assets/linux-aarch64/` 下的二进制。

```sh
probe="$HOME/.codex/skills/qualityprobe-cli/bin/qualityprobe-cli"
```

Windows PowerShell 按操作系统架构选择包内的 `.exe`。后续命令用 `& $probe` 调用，例如 `& $probe verify --design $design`。

```powershell
$arch = switch ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture) {
    'X64'   { 'x86_64' }
    'Arm64' { 'aarch64' }
    default { throw "需要 x64 或 ARM64 Windows" }
}
$probe = "$HOME/.codex/skills/qualityprobe-cli/assets/windows-$arch/qualityprobe-cli.exe"
```

如果 skill 安装在其他位置，将上述路径的前缀改为实际安装目录。

```sh
"$probe" specs export "$design" --output .ai/specs.tsv
"$probe" specs check "$design" .ai/specs.tsv
```

根据生成的编号和项目真实用例编写 `.ai/plan.tsv`。表头依次为 `spec_id`、`method`、`target`、`assertion`，用制表符分隔。已有经确认的计划时先核对并复用。计划中的每项都应能在项目内定位到具体目标与测试函数。

```sh
"$probe" verify --design "$design"
"$probe" coverage --design "$design"
```

`verify` 运行计划中的测试，将本次完整执行的结果写入 `.ai/evidence.tsv`，同时在 `.ai/runs/` 保留计划、证据和日志。`coverage` 从同一项目读取 `.ai/specs.tsv`、`.ai/plan.tsv` 和 `.ai/evidence.tsv`，可以离线复核。

全部覆盖返回 0，存在失败或缺失返回 1，输入漂移、日志不符或工具错误返回 2。遇到 2 时先处理本次错误，顶层证据仍对应上次完整执行。向用户报告覆盖分数、失败或缺失的规格编号、原文章节及对应日志。
