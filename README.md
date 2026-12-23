# qualityprobe-cli

**设计里承诺的功能，哪些已经在当前实现上通过验收？** qualityprobe-cli 让 coding agent 从设计原文提取可观察的行为，为每条规格编写验收测试。配套 CLI 可以独立运行，逐条报告通过、失败和缺失，并保存可离线复核的证据。

假设设计里有 10 条已确认规格，7 条通过、2 条被测试发现有缺陷、1 条还没有测试。报告会给出 **`Coverage: 7/10`** 和 **`Reach: 9/10`**。失败项会列出设计章节和具名用例，方便追查实际行为偏离了哪条承诺。两个数字都按规格编号计数。

转测前先看哪些编号需要修复或补验。转测后发现功能问题，可以用当时的设计、清单和报告追查漏在哪一步。[暂停沙箱的拆分示例](skills/qualityprobe-cli/references/fe-wiki-review.md#pause-a-sandbox) · [转测问题单回查](skills/qualityprobe-cli/references/historical-defects.md#investigate-a-defect-found-after-handoff)

**测试全通过时，怎样发现设计与实现仍有出入？** 例如设计规定退款金额达到 100 时拒绝，测试只覆盖 99 和 101。从 [v0.12.0](docs/releases/v0.12.0.md) 起，可用 skill 先盘点实际代码路径，再按规格核对。若实现只拒绝大于 100 的退款，评审者可登记边界冲突。额外发送通知的行为如果没有设计归属，也会被单独列出。即使实测覆盖率为 2/2，巡检仍返回 1。[运行退款示例](skills/qualityprobe-cli/references/implementation-review.md#a-passing-suite-misses-a-boundary-and-a-side-effect) · [双向检视与报告](docs/inspection.md#核对设计与实现)

开发者可以从[原文与规格复核](skills/qualityprobe-cli/references/source-review.md)、[两版巡检](docs/inspection.md)和[设计评审盲测](evals/README.md)进入相应流程。

## 用属性测试找出设计与实现的差异

从 [v0.13.0](docs/releases/v0.13.0.md) 起，可以把能区分两种实现的输入列为必测项。例如设计要求退款金额达到 100 时拒绝，即使生成器从 101 起步，下面的用例也会实际调用金额为 100 的请求。先用 `capabilities` 确认当前构建含 `verify.probe-example.v1`。完整的[可运行示例](skills/qualityprobe-cli/references/property-testing.md)随 skill 一起发布。

```python
@pytest.mark.spec("REF-LIMIT")
@pytest.mark.probe_example("at limit", amount=100)
@given(amount=st.integers(min_value=101))
def test_rejection(amount):
    actual = Refunds().submit("first", amount)
    assert actual == "rejected", f"expected=rejected actual={actual}"
```

如果实现只拒绝超过 100 的请求，报告会在 `REF-LIMIT` 下列出 `at limit`、`amount=100` 和 `expected=rejected actual=accepted`。如果测试体跳过了这个值的比较，报告会指出 `MISSING`。修复后用 `challenge` 在同一用例上补验原反例。重试响应正确但重复入账的错误，还需按请求键逐步核对账面余额。[属性证据与反例](docs/coverage.md#核对属性测试的输入和结果) · [性能对照](docs/performance.md)

## 第一次使用

Agent 在设计阶段、开发阶段和质量巡检中都必须使用本 skill。设计时从原文整理可独立验收的规格与待决问题，开发时若会话中没有需求表，先对照存量 spec 和本次改动补建，再用真实入口验证已确认的规格。质量巡检时对照设计基线复核对应版本的验收报告，指出哪些规格失败、哪些还缺证据。消费项目可将这条约定写入自己的 `AGENTS.md`。本 skill 生成的设计、测试与证据统一放在项目根目录的 `.ai/qualityprobe/`。

1. **选择与你的 CLI 匹配的文档。** 从 v0.9.3 起，在任意目录运行 `qualityprobe-cli version` 即可读取版本。等价写法 `--version` 和 `-V` 从 v0.8.0 起可用。运行 `qualityprobe-cli capabilities` 可查看此二进制支持的功能。自动化工具可用 `capabilities --format json` 读取 `schema_version`、`cli_version`、`platform` 和版本化的能力 ID 列表 `capabilities`。例如 `challenge.v1` 表示支持冻结断言对照。旧版本可按发布标签查看文档。[v0.7.0 使用文档](https://github.com/coolplayagent/qualityprobe-cli/blob/v0.7.0/README.md) · [从当前源码构建](docs/acceptance.md)
2. **安装 skill。** 可使用本机构建的 skill 包，也可从 Release 下载与你要运行的流程匹配的 `qualityprobe-cli-vX.Y.Z.tar.gz`，解压到 coding agent 的 skills 目录。例如 Codex 的入口为 `~/.codex/skills/qualityprobe-cli/SKILL.md`。从 v0.11.0 起，skill 指引和示例统一使用英文，CLI 继续接受中文和英文需求表。一个发布包同时包含 Linux 和 Windows 的 x86_64、ARM64 可执行文件，按 `assets/<平台>/` 存放。自 `v0.6.0` 起，直接运行对应平台目录里的 CLI。升级已有安装时，请整体替换 skill 目录。[发布包与校验和](https://github.com/coolplayagent/qualityprobe-cli/releases) · [各平台的启动路径](skills/qualityprobe-cli/SKILL.md#run-acceptance-in-a-consumer-project)
3. **给 agent 一个具体功能。** 在待测项目根目录发出下面这样的请求，或跟着快速上手手动运行。消费项目可以使用任意实现语言。运行 Python 属性测试需准备 pytest 和 Hypothesis，仅导入原生 JUnit XML 或离线复核时只需预编译 CLI。[跟做一次验收](docs/quickstart.md)

> 使用 qualityprobe-cli 验收“分批退款”。先找到设计章节，把允许退款和累计退款上限分别编号，再通过订单接口验证。告诉我哪些规格通过、哪些失败、哪些还没测，失败时给出可重放的输入。

已有规格和测试时，可从消费项目根目录直接运行。下面以 Linux x86_64、设计位于 `docs/specs/`、skill 安装在 Codex 默认目录为例。

```sh
probe="$HOME/.codex/skills/qualityprobe-cli/assets/linux-x86_64/qualityprobe-cli"
"$probe" specs export docs/specs --output .ai/qualityprobe/specs.tsv
"$probe" verify --design docs/specs
"$probe" coverage --design docs/specs
```

`verify` 退出 0 或 1 时复核本批结果，退出 2 时先排查错误，顶层索引可能仍指向旧批次。自 [v0.11.0](docs/releases/v0.11.0.md) 起，同一规格下如有多个关键用例，可从上次已复核的完整批次导出候选清单，对照这次设计和反例确认范围。执行和巡检都可用 `--case-plan` 核对。这样即使正常退款仍然通过，漏掉超额退款用例也会显示 `MISSING`。用本机 `capabilities` 确认可用选项。

## 文档

| 想完成的事 | 从这里开始 |
|---|---|
| 给一个真实命令写两条规格，看到覆盖从 1/2 变成 2/2 | [快速上手](docs/quickstart.md) |
| 理解通过率与触达率，接入原生报告，追查一次失败 | [规格、覆盖率与证据](docs/coverage.md) |
| 防止分片、过滤或改绑漏掉关键用例，核实断言能发现错误 | [必测清单与断言](docs/guardrails.md) |
| 确认原文是否改变，核对目标构建、基线差异与裁决出处 | [原文指纹](skills/qualityprobe-cli/references/source-review.md#pin-the-reviewed-sources) · [版本巡检](docs/inspection.md) |
| 复跑大批次验收、内存与耗时对照 | [性能测量](docs/performance.md) |
| 了解设计定位、原文复核与功能验收如何交接，以及 CLI 如何归档 | [架构与职责](docs/architecture.md) |
| 构建项目、重跑发布验收，或复核下载的证据包 | [构建与发布验收](docs/acceptance.md) |
| 核对 qualityprobe-cli 自身承诺了哪些可测试的行为 | [项目功能规格](docs/specs/qualityprobe.spec.md) |

项目采用 [MIT 许可证](LICENSE)。
