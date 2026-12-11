# 构建与发布验收

使用预编译包验收自己的项目，可直接从[快速上手](quickstart.md)开始。维护者可以用本页的步骤在发布前验证安装包，使用者则可以从下载的证据包复核某一版本的验收结果。

## 构建当前分支

从本仓库根目录执行。Linux x86_64 开发机用项目指定版本的 Bazel（或 Bazelisk）运行测试并打出本机 skill 包。安装包测试会从临时消费目录调用**已解压的** CLI，可发现漏装指引、程序执行权限或相对路径错误。[Bazel 版本](../.bazelversion) · [安装包测试](../tests/bazel/installed_skill.rs)

```sh
bazel test //...
bazel build -c opt //:host_skill_archive
work=$(mktemp -d)
tar -xzf bazel-bin/host_skill_archive.tar.gz -C "$work"
probe="$work/qualityprobe-cli/assets/linux-x86_64/qualityprobe-cli"
"$probe" --help
```

这时可以在同一个终端进入消费项目，使用 `"$probe"`。要让 coding agent 加载本机包，可将解压得到的整个 `qualityprobe-cli/` 安装到该 agent 的 skills 目录。

在 Windows 或 Linux ARM64 上开发、只需要当前分支 CLI 时，也可在装有本机 Rust 工具链的开发机运行 `cargo build --release --locked`。Linux 将 `probe` 设为构建出的 `target/release/qualityprobe-cli` 的绝对路径。Windows PowerShell 使用 `$probe = (Resolve-Path target/release/qualityprobe-cli.exe).Path` 和 `& $probe --help`。使用发布包的消费项目直接调用包内的预编译程序。

## 在 Linux 本机复现发布验收

接上面的本机包构建步骤，从仓库根目录运行。将设计和测试复制到新的消费目录，可以保留开发工作区已有的 `.ai/qualityprobe/`。这里的 `QUALITYPROBE_CLI` 供**仓库自己的黑盒测试**调用已安装的原生二进制，`QUALITYPROBE_PYTHON` 供 CLI 选择 pytest 解释器。发布流水线使用 Python 3.12。[仓库的验收用例](../tests/qualityprobe/test_acceptance.py)

```sh
python3 -m venv "$work/venv"
export QUALITYPROBE_PYTHON="$work/venv/bin/python"
"$QUALITYPROBE_PYTHON" -m pip install pytest hypothesis
export QUALITYPROBE_CLI="$probe"

mkdir -p "$work/consumer/docs" "$work/consumer/.ai/qualityprobe"
cp -R docs/specs "$work/consumer/docs/"
cp -R tests/qualityprobe "$work/consumer/.ai/qualityprobe/tests"
cd "$work/consumer"

"$probe" specs export docs/specs --output .ai/qualityprobe/specs.tsv
"$probe" specs check docs/specs .ai/qualityprobe/specs.tsv
"$probe" verify --design docs/specs > .ai/qualityprobe/live.txt
"$probe" coverage --design docs/specs > .ai/qualityprobe/replay.txt
cmp .ai/qualityprobe/live.txt .ai/qualityprobe/replay.txt
head -n 2 .ai/qualityprobe/live.txt
```

`verify` 和 `coverage` 都应返回 0，`cmp` 应确认两个报告逐字相同。当前基线有 32 条已确认规格，预期为 `Coverage: 32/32`、`Reach: 32/32`。SPEC-07 验证原文引用，RUN-06 对照修复行为和保留行为，AUD-02、AUD-03 验证两版巡检。skill 自身的设计提取另用独立样本评估。[设计评审盲测](design-review-pilot.md)

SPEC-05 从解压包读取暂停沙箱示例，验收只测返回码时能否看到缺测的暂停状态。SPEC-06 从包内读取开发补表示例，核对存量约束、修复要求和待裁决行为的验收结果。[验收基线](specs/qualityprobe.spec.md)

## GitHub Actions 交付什么

PR 和推送到 main 的提交在 Linux 上运行 Bazel 测试，并从解压的 skill 执行完整验收与回放。发布任务对四平台包使用同一验收脚本，将 Git 提交 SHA 写入验收归档的 `revision.txt`。[提交检查](../.github/workflows/test.yml)

| 阶段 | 验收内容 |
|---|---|
| 原生构建 | Linux 和 Windows 各在 x86_64、ARM64 runner 上构建 CLI。用两条规格的夹具导入原生报告并运行 Python 属性测试，预期两项指标均为 1/2，退出码为 1。这样能检查缺失项是否被保留。 |
| 汇总打包 | 下载四个 runner 的产物，组装成只有 `qualityprobe-cli/` 一个顶层目录的 skill 包。检查每个原生文件的 CPU 架构、可执行权限和字节一致性，然后从解压目录运行项目自身的完整验收。 |
| 标签发布 | 将 skill 包、验收证据包和 `SHA256SUMS` 上传到同一 GitHub Release，再部署同版本的 Pages 报告。重试已有发布时，从已发布的证据包读取报告，保持页面与下载内容一致。 |

维护者选定标签后，运行 `python3 packaging/set_release_version.py vX.Y.Z`，将示例标签换为实际版本。该命令一次更新 Cargo、Bazel、归档文件名和 `SKILL.md` 的 `metadata.version`。运行 `bazel test //...` 刷新 Bazel 锁文件，将变更提交到同一个版本提交，再为该提交打标签。

`workflow_dispatch` 可预演构建与验收。推送 `vX.Y.Z` 标签触发正式发布。流水线检查标签与源码版本，并从打好的包内读取元信息，核对版本和四个平台的 `assets/` 目录。任一项不匹配都会在上传前报错。[发布工作流](../.github/workflows/release.yml) · [下载与报告](https://coolplayagent.github.io/qualityprobe-cli/)

## 离线复核已发布的证据

选定**同一标签**下的 CLI、证据包及校验和。下面以 `v0.6.0` 为例，在 Linux x86_64 上使用 GitHub CLI 下载。下载完成后的校验和复核可断网执行。旧版本的证据由该标签内的 CLI 解释。[Release 文件](https://github.com/coolplayagent/qualityprobe-cli/releases)

```sh
tag=v0.6.0
dist=$(mktemp -d)
gh release download "$tag" --repo coolplayagent/qualityprobe-cli --dir "$dist" \
  --pattern "qualityprobe-cli-$tag.tar.gz" \
  --pattern "qualityprobe-cli-acceptance-$tag.tar.gz" --pattern SHA256SUMS
cd "$dist"
sha256sum -c SHA256SUMS
mkdir evidence
tar -xzf "qualityprobe-cli-$tag.tar.gz"
tar -xzf "qualityprobe-cli-acceptance-$tag.tar.gz" -C evidence
probe="$dist/qualityprobe-cli/assets/linux-x86_64/qualityprobe-cli"
cd evidence
"$probe" coverage --design docs/specs > replay.txt
cmp .ai/report.txt replay.txt  # v0.6.0 的归档路径，当前源码生成 .ai/qualityprobe/report.txt
```
