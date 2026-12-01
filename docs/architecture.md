# 工程与交付

Rust 入口位于 `src/qualityprobe/main.rs`，对应 Bazel 目标 `//src/qualityprobe:qualityprobe-cli`。`//src/qualityprobe/coverage` 内的领域模型表示规格、断言结果和覆盖规则，应用层核对完整测试计划，基础设施负责读写 TSV 和运行 Bazel。Markdown 设计解析使用 pulldown-cmark，属性测试使用 proptest。

skill 的发布源是 `skills/qualityprobe-cli/`。根目录的 Bazel 目标组装该目录、许可证和二进制。Cargo 清单和锁文件用于声明 Rust 依赖。从仓库根目录运行：

```sh
bazel test //...
bazel build -c opt //:skill_archive
mkdir -p output
cp bazel-bin/qualityprobe-cli-v0.2.0.tar.gz output/
```

使用 Bazel 9.2.0 或 Bazelisk。发布包面向 Linux x86_64 GNU（glibc 2.34 或更新版本）。重新测试下游项目需要可调用的 Bazel；离线复核归档只需解压出的 CLI、设计文件、计划与对应证据。
