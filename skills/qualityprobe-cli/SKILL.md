---
name: qualityprobe-cli
description: Agent 在设计阶段、开发阶段和质量巡检中都必须使用本 skill。设计时从需求原文提取可验收行为和待裁决项，开发会话缺需求表时，从存量 spec 和本次修改补建，再用 pytest 或 JUnit 逐项验收。质量巡检时对照设计基线复核验收覆盖率和触达率，列出失败、漏测的规格编号及证据路径。
metadata:
  short-description: 从设计提取功能清单，在开发验收和质量巡检中逐项核对覆盖与漏测。
  version: "0.9.5"
  author: stevetdp
  maintainer: coolplayagent
  license: MIT
  homepage: https://coolplayagent.github.io/qualityprobe-cli/
  repository: https://github.com/coolplayagent/qualityprobe-cli
  documentation: https://github.com/coolplayagent/qualityprobe-cli/tree/main/docs
  platforms: "linux-x86_64, linux-aarch64, windows-x86_64, windows-aarch64"
  runtime: Python 验收使用 pytest，属性测试另需 Hypothesis。导入现有 JUnit XML 或离线复核只需包内 CLI。
---

# Qualityprobe CLI

| 使用时机 | Agent 的工作与交付 |
|---|---|
| 设计阶段（新设计或修订） | 定位原文，按业务结果拆分编号，用区分两种解释的例子提出待决问题，导出并核对已确认的基线。 |
| 开发阶段（实现、修复或重构） | 定位本次受影响的编号和预期。会话中没有可用的需求表时，先按「需求表尚未建立时」从存量 spec 和本次修改建表。用真实入口执行具名断言，复核同一批结果，报告失败、缺失及证据路径。 |
| 质量巡检（转测前检查或定期复查） | 核对巡检版本、设计基线和验收批次，用 `coverage` 复核对应证据。报告 Coverage、Reach 及 FAIL、MISSING 的编号和证据路径，单列 PENDING。缺少对应批次时标明缺少的证据。 |

本 skill 的产物统一放在消费项目根目录的 `.ai/qualityprobe/`。设计原文、已有测试和原生报告作为输入。新整理的需求表放在 `design/` 下，按原文章节标明来源文件、版本或 FE 编号。新验收测试放在 `tests/`，历史缺陷实验放在 `challenges/`，这些子目录均相对于 `.ai/qualityprobe/`。

每条验收规格写成可以从外部观察的业务结果。同一请求的返回码正确时，业务状态仍可能出错；原文分别承诺了两者，就给它们各一个编号，让漏测的结果能单独显示为 `MISSING`。若自然语言有两种合理解释，先给一个能区分它们的例子，等待需求方确认。

## 定位指定功能的设计文档

主 agent 给出消费项目根目录和目标功能（功能名、需求编号或一句行为描述），有云捷 FE 编号时一并传入。分别查看仓库和子模块中已有的 `codespec/`、`specs/` 等目录，再沿 README 和文档索引查找项目自定义的设计位置。按正文确认功能行为，普通设计稿即使采用自定义文件名、未使用 SDD 模板或尚无需求表，也应纳入查找。

如果工具支持独立会话，就在空白会话中使用[设计 spec 定位指引](agents/design-spec-locator.md)，只传指引、项目根目录和目标功能。无法创建空白会话时，主 agent 按同一指引只读查找。云捷管理的功能可用 `cdo` 核实 FE 设计桌面上的原文。

云捷 FE 交接完整 Wiki 和九章覆盖表。标出各章的实质行为、模板占位及明确声明不涉及的依据，并按原文章节组织需求表。[全文提取示例](references/fe-wiki-review.md)

将命中的路径、章节和依据一起交给后续分析。若候选指向不同功能，主 agent 根据区分点向用户提一个问题。查无匹配时，向用户说明已查范围和关键词。

## 需求表尚未建立时

开发中途接手时，先找与本次功能和版本匹配的已确认表。已有完整表就复用原编号。只有部分条目时，在派生表中保留适用的原编号并补齐。没有可用表时，直接在本次产物目录的 `design/<功能>.spec.md` 建表。

1. 确定本次修改范围。在 Git 项目按任务基线查看已提交差异、暂存区、工作区和相关新增文件。用请求、变更文件中的入口或业务术语回查存量 spec，沿调用关系查找仍须保持的约束。纯重构也要列出受影响入口原有的承诺。
2. 将改动逐项对回原文章节和本次已明确的变更要求。正式行写来源所承诺的预期，即使当前实现与它不符。仅在代码或测试中发现的新行为写成 `-Q` 候选，标出待裁决点。找不到匹配 spec 时记录检索范围，按已有请求与改动先建表。
3. 在对应表格前记下各编号的来源（路径、章节或需求号）和变更位置（文件、入口或提交）。复核受影响的新增、修改、移除和需保持的行为，再按下文导出、校验并交给验收。参见[从一次导出修复补建需求表](references/change-baseline.md)。

设计文档往往只有流程图、字段表和可靠性表格，没有可以直接验收的需求表。把设计文档交给 [设计约束审查 agent](agents/design-constraint-reviewer.md)，它先把这些内容梳理成带标记的需求表并生成 `specs.tsv`，再审查成对定义、终态再处理、周期任务改写和重复触发四类会造成事故的缺口，把缺口作为 `-Q` 后缀的候选行补进同一张表。文档没有给出的数值写成 `【待定】`，由需求方填写，不由 agent 自拟。需求方逐条确认后，候选行转为正式条目。未确认的候选行不绑定测试。

## 从设计到断言

原文已有已确认需求表时直接读取。需要提取、补表或修改候选时，在 `.ai/qualityprobe/design/` 中维护派生的 `*.spec.md`，保留原文章节和定位。字段为「编号、模块、功能描述」。将 `<!-- qualityprobe:requirements -->` 单独写在表格前一段。目录模式递归读取所有 `*.spec.md`，也可指定单个 Markdown 文件。需求表中的编号在设计基线内保持唯一。

从选定的需求表导出 `specs.tsv`，其中同时保留正式条目和候选条目。仅已确认的规格进入验收分母。先复核原文中的前置条件、边界和异常是否已进入表格。CLI 逐字段校对表内条目，自然语言约束的完备性由需求评审确认。原文或裁决发生变化时，同步派生表并重新导出。

| 方法 | 选择与写法 |
|---|---|
| `example` | 有已知输入和具体结果时走真实入口，比较完整输出。覆盖示例应同时检查分数、缺失项及退出码。 |
| `property` | 为一类输入写出依据规格可独立判断的性质。用 Hypothesis 生成合法数据及刻意选择的边界，如重复和重排证据后完整报告相等。保留失败日志中的缩减反例。 |
| `integration` | 对跨模块的流程从用户入口执行，核对最终状态。例如解压发布包、运行 CLI，再检查逐项结果。 |

编写生成器、选择独立预期或复核跨模块边界时，参见[测试设计与反例示例](references/test-design.md)。

[功能验收 agent](agents/functional-acceptance.md) 从设计原文推导断言，通过真实 CLI、服务或公开接口观察结果。在 `.ai/qualityprobe/tests/` 下为每个具名 pytest 用例绑定一个 `@pytest.mark.spec("规格编号")`。一条规格可以有多个用例。多条规格共用准备步骤时，拆成独立用例或使用按参数分别标记的 `pytest.param`。原生测试可提供 [JUnit 报告](references/native-junit.md)。一个原生 testcase 同时断言多条规格时，为各编号重复写入 `spec_id` 并以 `verify --binding shared` 导入。Go 项目可用随包的 [Go / GoConvey 转换配方](references/go-test.md)。Java、C++ GoogleTest、Rust 和 Node.js 项目使用[原生框架接入配方](references/native-frameworks.md)。有修复前后的实现时，按[历史缺陷盲测](references/historical-defects.md)验证断言能否区分它们。

## 在消费项目中验收

从待测项目的根目录开始，将 `design` 设为该项目已确认的 Markdown 文件或设计目录。以下命令使用安装包内的 CLI。Linux 与 WSL 可用 `uname -m` 确认架构。下面的命令适用于返回 `x86_64` 或 `aarch64` 的主机，返回 `arm64` 时使用 `linux-aarch64` 目录。

```sh
probe="$HOME/.codex/skills/qualityprobe-cli/assets/linux-$(uname -m)/qualityprobe-cli"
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

需要判断本机 CLI 是否支持某一步时，运行 `"$probe" version` 和 `"$probe" capabilities --format json`。两项查询均可离线执行。`--version` 和 `-V` 输出相同的版本行，也适用于 v0.8.0 起的旧版。根据 JSON 的 `schema_version` 解析 `capabilities` 数组，例如 `verify.junit.v1` 表示可导入原生报告，`challenge.v1` 表示可做历史缺陷对照。

```sh
"$probe" specs export "$design" --output .ai/qualityprobe/specs.tsv
"$probe" specs check "$design" .ai/qualityprobe/specs.tsv
```

在同一项目验收多个 FE 时，将 `artifacts` 设为 `.ai/qualityprobe/<FE>`，派生设计和测试分别放入其 `design/`、`tests/`。清单导出到该目录，验收及复核使用同一个目录。

```sh
artifacts=".ai/qualityprobe/$fe"
design="$artifacts/design"
"$probe" specs export "$design" --output "$artifacts/specs.tsv"
"$probe" specs check "$design" "$artifacts/specs.tsv"
"$probe" verify --design "$design" --artifacts "$artifacts"
"$probe" coverage --design "$design" --artifacts "$artifacts"
```

使用 Python 验收的环境需安装 pytest，属性测试另需 Hypothesis。通过 `QUALITYPROBE_PYTHON` 可指定虚拟环境的解释器。默认发现目录为 `.ai/qualityprobe/tests/`，可用 `--tests 路径` 指定其他目录或文件。

```sh
"$probe" verify --design "$design"
"$probe" coverage --design "$design"
```

从消费项目根目录运行。仅导入原生报告的项目可直接用预编译 CLI。每批验收将规格快照、pytest 日志、原始报告和校验和保存在 `.ai/qualityprobe/runs/`。最新完整批次由 `.ai/qualityprobe/evidence.tsv` 指向，复核只需 CLI 和归档。

`Coverage` 统计所有关联断言通过的规格，`Reach` 统计实际得到业务断言通过或失败结论的规格。两者的分母都是已确认规格。报告逐项给出 PASS、FAIL、MISSING 或 PENDING、章节和用例。未确认或含待定值的条目另列。全部已确认项通过返回 0，部分失败、缺失或尚无已确认规格返回 1，输入和运行工具错误返回 2。

转测前先列出需要处理的 `FAIL`、`MISSING` 编号及对应证据，再给出覆盖率和待裁决项。已有转测问题单时，按[问题单回查](references/historical-defects.md#转测问题单回查)找出漏列的功能、缺失的验收或未识别错误的断言。
