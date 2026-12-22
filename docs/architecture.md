# 架构与职责

qualityprobe-cli 有两个入口。开发者可以直接运行预编译 CLI，也可以让 coding agent 从一个功能名开始，定位设计、整理清单并编写验收测试。两条路径共用同一份规格清单和同一套判定规则。[skill 入口](../skills/qualityprobe-cli/SKILL.md) · [CLI 入口](../src/qualityprobe/main.rs)

## 从功能指引到断言

| 任务 | 输入 | 交给下一步的结果 |
|---|---|---|
| [设计定位](../skills/qualityprobe-cli/agents/design-spec-locator.md) | 消费项目根目录、功能名、需求编号或行为描述 | 设计文档的项目相对路径、章节和匹配依据。有多个同名候选时交由主 agent 澄清。 |
| [设计约束审查](../skills/qualityprobe-cli/agents/design-constraint-reviewer.md) | 云捷 FE 的完整 Wiki、逐章覆盖表及其他设计的相关正文 | 按行为编号的需求表，由 CLI 导出 `specs.tsv`。原文未决定的值留待需求方确认。 |
| [原文复核](../skills/qualityprobe-cli/agents/source-reviewer.md) | 已冻结的原文，初读后再接收派生表与映射 | 独立列出的结果、语义差异及未决项。跨会话可另存已登记原文的版本指纹。 |
| [实现检视](../skills/qualityprobe-cli/agents/implementation-reviewer.md) | 目标构建的实现、变更和调用链，盘点后再核对设计与断言 | 按行为编号的源码依据、与当前规格的映射、缺口和最小反例。 |
| [功能验收](../skills/qualityprobe-cli/agents/functional-acceptance.md) | 已确认的规格、设计章节、可调用的真实接口 | 带规格编号的 pytest 用例，或可复核的原生测试证据。失败时交回用例和可重放的输入。 |

定位时优先搜索项目和子模块中的 `codespec/`、`openspec/`、`specs/`。若给出了云捷 FE 编号，或云捷项目的设计只在设计桌面，可以通过已配置的 `cdo` 读取并核对原文。支持独立会话的宿主只向定位 agent 传必要输入，其余宿主由当前 agent 执行同一份指引。

普通设计的独立复核者先读原文，再与派生表和逐行摘录核对。通过 `specs trace` 可以复核摘录、行号、编号和处理状态。评审者负责发现遗漏的承诺、没有依据的承诺和业务歧义。[来源复核约定](../skills/qualityprobe-cli/references/source-review.md)

## CLI 怎样得到结论

```mermaid
flowchart LR
    D["设计 Markdown"] --> E["specs export"]
    E --> S[".ai/qualityprobe/specs.tsv"]
    S --> V["verify"]
    K["经审核的必测用例清单（可选）"] --> V
    P["带编号的 pytest 用例"] --> V
    J["原生 JUnit XML"] --> V
    V --> A["本次运行归档"]
    A --> C["coverage"]
    S --> C
    D --> C
    C --> R["通过率、触达率、逐项证据"]
    A --> I["inspect"]
    M["实现盘点、归属及目标源码（可选）"] --> I
    K --> I
    B["两版设计、目标构建与可选的裁决出处"] --> I
```

1. **读设计。** 解析器从带标记的表格提取条目，保留来源和完整标题路径。`verify` 和 `coverage` 在读取清单时都会按设计核对字段。这一步能发现条目遗漏或漂移，正文里的业务规则是否已经整理充分则由设计评审判断。[设计解析](../src/qualityprobe/coverage/design.rs)
2. **收集证据。** 预编译 CLI 内嵌 pytest 采集器，调用消费项目选定的解释器。原生报告也可以单独导入。两种来源最终都关联到「规格编号、具名用例、实际结果」。Rust 和 Bazel 用于开发及打包 qualityprobe-cli，消费项目可沿用自己的技术栈。[pytest 采集器](../src/qualityprobe/coverage/pytest_runner.py) · [JUnit 导入](../src/qualityprobe/coverage/junit.rs)
3. **归档与判定。** CLI 在新批次目录中保存规格快照与来源文件，复核成功后原子替换顶层证据索引。发布结果同时带回该批次的[固定索引路径](coverage.md#按固定批次索引复核)，直接来自本次分配的目录。后续更新顶层指针不影响历史批次。`coverage` 重新校验归档并按同一规则生成报告，离线复核时无需执行被测代码。[运行归档](../src/qualityprobe/coverage/audit.rs) · [逐项状态](../src/qualityprobe/coverage/domain.rs)

必测范围与结果分开处理。[清单模块](../src/qualityprobe/coverage/plan.rs)按原始四列绑定核对收到的用例，归档保留排序后的规范清单。未启用时跳过必测索引。每份 XML 从校验过的同一份字节解析，结果逐片归并，日志用固定缓冲区校验。[判定模块](../src/qualityprobe/coverage/application.rs)按编号收集结果，统一排序去重并保留相反结论。最后把缺席绑定交给领域对象判定，避免缺席被同编号的通过覆盖。[性能测量](performance.md)

[来源检查](../src/qualityprobe/coverage/trace.rs)按相对路径归组，一次读取一个原文。可选指纹随原文、映射和设计交接，独立于验收归档。[巡检](inspection.md)以归档为依据，先核对版本、基线及可选清单，再输出目标计数。需要时另外要求裁决出处。各类校验和都用于发现输入漂移，来源可信度由外部版本记录和审核流程保证。

[实现检视模块](../src/qualityprobe/coverage/implementation.rs)复用原文引用的路径和摘录校验。它按行为编号连接盘点与映射，再按规格编号核对当前设计。与运行证据分开判定。输入错误先于报告输出，缺口与实测失败可以并列。操作方式见[双向检视](inspection.md#核对设计与实现)。

默认每个具名用例关联一个规格。历史缺陷实验使用 `challenge`，为同一份冻结测试传入两个目标文件，把两侧归档保存在 `.ai/qualityprobe/challenges/`。正常验收只发布到 `.ai/qualityprobe/runs/`。[历史缺陷对照方法](../skills/qualityprobe-cli/references/historical-defects.md)

一个属性测试即使生成数百个样本，也只影响其绑定的规格。计数、状态和退出码的完整定义见[报告口径](coverage.md)。

## 源码与发布包

[Bazel 仓库配置](../REPO.bazel)将生成的 `.ai/qualityprobe/` 排除在本仓库的包发现之外，防止其中的独立工程副本被 `bazel test //...` 当成发布源码。

仓库的 `skills/qualityprobe-cli/` 保存 skill 入口、agent 指引和测试设计参考。安装后，消费项目从对应操作系统和 CPU 架构的 `assets/<平台>/` 目录直接运行 CLI。目标 `//:host_skill_archive` 用于 Linux x86_64 开发机验收。发布目标 `//:skill_archive` 从 `release-inputs/<平台>/` 接收四个原生 runner 的二进制，装入同一个归档的 `qualityprobe-cli/assets/<平台>/`。[打包规则](../BUILD.bazel) · [构建和发布验收](acceptance.md)
