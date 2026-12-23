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
mkdir -p "$work/consumer/docs" "$work/consumer/tests" "$work/consumer/packaging"
cp -R docs/specs "$work/consumer/docs/"
cp -R tests/qualityprobe "$work/consumer/tests/"
cp packaging/verify_skill.sh "$work/consumer/packaging/"
cd "$work/consumer"

build_id="local-$(sha256sum "$probe" | cut -d ' ' -f 1)"
bash packaging/verify_skill.sh "$probe" "$build_id"
```

[验收脚本](../packaging/verify_skill.sh)会设定 `QUALITYPROBE_CLI`，执行 `specs export`、`specs check` 和带清单的 `verify`。它从本次诊断中取出[固定批次索引](coverage.md#按固定批次索引复核)，对照 `coverage` 的退出码和完整报告，用 `inspect` 核对同版设计、构建标识和必测范围。最后核对顶层指针仍指向这批结果。当前源码基线预期 `Coverage: 75/75`、`Reach: 75/75` 和 `Required bindings present: 97/97`。同版巡检只证明本批与给定输入匹配，版本变化需另用[两份设计](inspection.md)检查。

仓库自验使用[审定的清单](../tests/qualityprobe/case-plan.tsv)。保留 `tests/qualityprobe/` 这一相对路径，它是这里的 pytest 用例身份的一部分。新增、改名或移除具名用例时，逐项复核原有场景、参数和编号，说明被替代或取消的依据。可用下列命令检查增量，避免直接用实收清单改写审核结果。

```sh
"$probe" cases export .ai/qualityprobe/evidence.tsv --output .ai/qualityprobe/proposed.tsv
diff -u tests/qualityprobe/case-plan.tsv .ai/qualityprobe/proposed.tsv
```

清单允许额外用例。检查删减时还要查看现场与回放里的 `absent`，导出会保留缺席义务。输入错误时先查标准错误和批次路径，旧索引可能仍在。[断言与用例护栏](guardrails.md) · [设计评审盲测](design-review-pilot.md) · [大批次对照](performance.md)

IMPL-01 至 IMPL-06 核对实现盘点、代码摘录、归属与实测结果。IMPL-07 从解压包运行退款示例，核实边界冲突、通知副作用与补测后的失败。SPEC-05 从解压包读取暂停沙箱示例，验收只测返回码时能否看到缺测的暂停状态。SPEC-06 从包内读取开发补表示例，核对存量约束、修复要求和待裁决行为的验收结果。[验收基线](specs/qualityprobe.spec.md)

PROP-01 至 PROP-14 检查属性采集、具名输入、反例补验和[随包退款示例](../skills/qualityprobe-cli/references/property-testing.md)。[采集测试](../tests/qualityprobe/test_properties.py)在两个实现上改变自然抽样的输入，核对新侧是否实际执行过旧反例。[示例测试](../tests/qualityprobe/test_property_guide.py)分别引入单项错误，再用两种合规实现复核。COV-01 另以独立结果集合检查重复及乱序的原生报告。

## GitHub Actions 交付什么

PR 和推送到 main 的提交在 Linux 上运行 Bazel 测试，并从解压的 skill 执行完整验收与回放。发布任务对四平台包使用同一验收脚本，将 Git 提交 SHA 写入验收归档的 `revision.txt`。[提交检查](../.github/workflows/test.yml)

| 阶段 | 验收内容 |
|---|---|
| 原生构建 | Linux 和 Windows 各在 x86_64、ARM64 runner 上构建 CLI。用两条规格的夹具导入原生报告并运行 Python 属性测试，预期两项指标均为 1/2，两个必测绑定均已收到，具名输入 `duplicate receipts` 通过，退出码为 1。离线回放相同，问题视图保留缺失项。 |
| 汇总打包 | 下载四个 runner 的产物，组装成只有 `qualityprobe-cli/` 一个顶层目录的 skill 包。检查解压后的 skill 文本，发现中文时指出文件和行号并停止发布。检查每个原生文件的 CPU 架构、可执行权限和字节一致性，然后从解压目录运行项目自身的完整验收。 |
| 标签发布 | 将 skill 包、验收证据包和 `SHA256SUMS` 上传到同一 GitHub Release，再部署同版本的 Pages 报告。重试已有发布时，从已发布的证据包读取报告，保持页面与下载内容一致。 |

维护者选定标签后，运行 `python3 packaging/set_release_version.py vX.Y.Z`，将示例标签换为实际版本。该命令一次更新 Cargo、Bazel、归档文件名和 `SKILL.md` 的 `metadata.version`。运行 `bazel test //...` 刷新 Bazel 锁文件。可在 `docs/releases/vX.Y.Z.md` 中提供该版本的发布说明，未提供时由 GitHub 自动生成。将变更提交到同一个版本提交，确认 main 上的检查通过后再为该提交打标签。

`workflow_dispatch` 可预演构建与验收。推送 `vX.Y.Z` 标签触发正式发布。流水线检查标签与源码版本，并从打好的包内读取元信息，核对版本和四个平台的 `assets/` 目录。任一项不匹配都会在上传前报错。[发布工作流](../.github/workflows/release.yml) · [下载与报告](https://coolplayagent.github.io/qualityprobe-cli/)

## 离线复核已发布的证据

从 v0.11.0 起，验收包附带审核用的 `tests/qualityprobe/case-plan.tsv` 与同版 `.ai/qualityprobe/inspection.txt`。复核时从对应提交或另存的审核记录取得独立清单，核对构建和固定批次，再逐字比较验收报告和巡检记录。

选定**同一标签**下的 CLI、证据包及校验和。下面以 `v0.13.0` 为例，在 Linux x86_64 上使用 GitHub CLI 下载。下载完成后的校验和复核可断网执行。旧版本的证据由该标签内的 CLI 解释。[Release 文件](https://github.com/coolplayagent/qualityprobe-cli/releases)

```sh
set -eu
tag=v0.13.0
repo=coolplayagent/qualityprobe-cli
dist=$(mktemp -d)
sha=$(gh api "repos/$repo/commits/$tag" --jq .sha)
gh api -H 'Accept: application/vnd.github.raw+json' \
  "repos/$repo/contents/tests/qualityprobe/case-plan.tsv?ref=$sha" > "$dist/approved.tsv"
gh release download "$tag" --repo "$repo" --dir "$dist" \
  --pattern "qualityprobe-cli-$tag.tar.gz" \
  --pattern "qualityprobe-cli-acceptance-$tag.tar.gz" --pattern SHA256SUMS
cd "$dist"
sha256sum -c SHA256SUMS
mkdir evidence
tar -xzf "qualityprobe-cli-$tag.tar.gz"
tar -xzf "qualityprobe-cli-acceptance-$tag.tar.gz" -C evidence
probe="$dist/qualityprobe-cli/assets/linux-x86_64/qualityprobe-cli"
cd evidence
work=.ai/qualityprobe
run=$(awk -F '\t' 'NR == 2 {print $1}' "$work/evidence.tsv")
evidence="$work/$run/evidence.tsv"
cmp ../approved.tsv tests/qualityprobe/case-plan.tsv
"$probe" coverage --design docs/specs --evidence "$evidence" > replay.txt
cmp "$work/report.txt" replay.txt
"$probe" inspect docs/specs docs/specs --revision "$sha" --evidence "$evidence" \
  --case-plan ../approved.tsv > inspection.txt
cmp "$work/inspection.txt" inspection.txt
head -n 5 replay.txt
```
