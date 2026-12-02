# 工程与交付

Rust 入口位于 `src/qualityprobe/main.rs`，Bazel 目标为 `//src/qualityprobe:qualityprobe-cli`。`//src/qualityprobe/coverage` 负责设计解析、通过和触达判定、执行记录与离线复核。预编译 CLI 内置 pytest 采集器，可调用消费项目的 Python 环境，也可直接导入原生测试的 JUnit XML。

skill 的 `agents/` 目录保存各项任务的 Markdown 指引。设计 spec 定位指引可由独立会话中的 agent 或当前 agent 执行。它以项目根目录和目标功能为输入，向后续分析提供设计原文的路径、章节和匹配依据。设计约束审查 agent 据此梳理带标记的需求表，调用 CLI 的 `specs export` 生成 `specs.tsv`，再复核四类设计缺口。功能验收 agent 从已确认规格推导断言，调用真实入口并报告运行结果。

根目录的 Bazel 规则组装 skill 内容、许可证和运行时。组包时将 `packaging/linux-launcher.sh` 安装为归档内可执行的 `qualityprobe-cli/bin/qualityprobe-cli`。Linux x86_64 开发机可运行 `bazel test //...` 和 `bazel build -c opt //:host_skill_archive`，取得供本机验收的归档。完整发布使用 `//:skill_archive`，从 `release-inputs/<平台>/` 读取四个原生构建产物，组装到归档的 `qualityprobe-cli/assets/<平台>/`。

## 发布

将 Cargo、Bazel 模块与归档名更新到同一版本后，可在 main 上通过 `gh workflow run release.yml --ref main` 预演构建和验收。发布时推送对应的 `vX.Y.Z` 标签。[发布工作流](../.github/workflows/release.yml) 验收后上传 skill 包、证据包和校验和到 GitHub Release，并将该版本的下载页与报告部署到 GitHub Pages。消费项目按需准备 Python 测试环境。离线复核只需已安装的 CLI、设计、规格清单和运行归档。
