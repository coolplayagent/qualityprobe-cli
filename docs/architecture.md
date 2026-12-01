# 工程与交付

Rust 入口位于 `src/qualityprobe/main.rs`，Bazel 目标为 `//src/qualityprobe:qualityprobe-cli`。`//src/qualityprobe/coverage` 定义规格、测试绑定、执行与证据复核。设计解析使用 pulldown-cmark，属性测试使用 proptest。

根目录的 Bazel 规则将 `skills/qualityprobe-cli/`、许可证和 Rust 可执行文件组装成单一顶层目录。使用 Bazel 9.2.0 或 Bazelisk，本地运行 `bazel test //...` 和 `bazel build -c opt //:skill_archive`，可在 `bazel-bin/` 取得归档。

## 发布

将 Cargo、Bazel 模块与归档名更新到同一版本后，将对应的 `vX.Y.Z` 标签推送到 GitHub。[发布工作流](../.github/workflows/release.yml) 验收后上传 skill 包、证据包和校验和到 GitHub Release，并将该版本的下载页与报告部署到 GitHub Pages。执行测试需要消费项目的 Bazel，离线复核只需已安装的 CLI、设计、计划和执行证据。
