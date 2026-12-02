# qualityprobe-cli

**设计里承诺的功能，哪些已经在当前实现上通过验收？** qualityprobe-cli 让 coding agent 从设计原文提取可观察的行为，为每条规格编写验收测试。配套 CLI 可以独立运行，逐条报告通过、失败和缺失，并保存可离线复核的证据。

假设设计里有 10 条已确认规格，7 条通过、2 条被测试发现有缺陷、1 条还没有测试。报告会给出 **`Coverage: 7/10`** 和 **`Reach: 9/10`**。失败项会列出设计章节和具名用例，方便追查实际行为偏离了哪条承诺。两个数字都按规格编号计数。

## 第一次使用

1. **选择与你的 CLI 匹配的文档。** 本页介绍从 `v0.5.0` 开始提供的 Python 验收流程，运行 `qualityprobe-cli --help` 可以看到 `verify` 的 `--tests` 和 `--junit` 参数。已发布的 `v0.4.0` 使用 Bazel/Rust 流程。安装最新版本可使用下方的发布包链接。[v0.4.0 使用文档](https://github.com/coolplayagent/qualityprobe-cli/blob/v0.4.0/docs/coverage.md) · [从当前源码构建](docs/acceptance.md#构建当前分支)
2. **安装 skill。** 可使用本机构建的 skill 包，也可从 Release 下载与你要运行的流程匹配的 `qualityprobe-cli-vX.Y.Z.tar.gz`，解压到 coding agent 的 skills 目录。例如 Codex 的入口为 `~/.codex/skills/qualityprobe-cli/SKILL.md`。一个发布包同时包含 Linux 和 Windows 的 x86_64、ARM64 可执行文件，按 `assets/<平台>/` 存放。自 `v0.6.0` 起，直接运行对应平台目录里的 CLI。升级已有安装时，请整体替换 skill 目录。[发布包与校验和](https://github.com/coolplayagent/qualityprobe-cli/releases) · [各平台的启动路径](skills/qualityprobe-cli/SKILL.md#在消费项目中验收)
3. **给 agent 一个具体功能。** 在待测项目根目录发出下面这样的请求，或跟着快速上手手动运行。消费项目可以使用任意实现语言。运行 Python 属性测试需准备 pytest 和 Hypothesis，仅导入原生 JUnit XML 或离线复核时只需预编译 CLI。[跟做一次验收](docs/quickstart.md)

> 使用 qualityprobe-cli 验收“分批退款”。先找到设计章节，把允许退款和累计退款上限分别编号，再通过订单接口验证。告诉我哪些规格通过、哪些失败、哪些还没测，失败时给出可重放的输入。

已有规格和测试时，可从消费项目根目录直接运行。下面以 Linux x86_64、设计位于 `docs/specs/`、skill 安装在 Codex 默认目录为例。

```sh
probe="$HOME/.codex/skills/qualityprobe-cli/assets/linux-x86_64/qualityprobe-cli"
"$probe" specs export docs/specs --output .ai/specs.tsv
"$probe" verify --design docs/specs
"$probe" coverage --design docs/specs
```

## 文档

| 想完成的事 | 从这里开始 |
|---|---|
| 给一个真实命令写两条规格，看到覆盖从 1/2 变成 2/2 | [快速上手](docs/quickstart.md) |
| 理解通过率与触达率，接入原生报告，追查一次失败 | [规格、覆盖率与证据](docs/coverage.md) |
| 了解定位、清单和验收三个 agent 如何交接，以及 CLI 如何归档 | [架构与职责](docs/architecture.md) |
| 构建项目、重跑发布验收，或复核下载的证据包 | [构建与发布验收](docs/acceptance.md) |
| 核对 qualityprobe-cli 自身承诺了哪些可测试的行为 | [项目功能规格](docs/specs/qualityprobe.spec.md) |

项目采用 [MIT 许可证](LICENSE)。
