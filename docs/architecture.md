# 工程与交付

`//src/qualityprobe/coverage` 是首个业务模块。领域层表示规格、断言结果和覆盖规则，应用层把规格与证据核对为逐项报告，基础设施层将 TSV 文件解码为输入。`//src/qualityprobe:qualityprobe-cli` 负责命令行参数、报告展示和退出码。测试依赖 proptest，发布的 Rust CLI 仅依赖标准库。

工程使用 Bazel 9.2.0 和 rules_rust。Cargo 清单和锁文件为 Bazel 声明和锁定第三方 crate。使用 Bazelisk 或匹配版本的 Bazel，从仓库根目录运行：

```sh
bazel test //...
bazel build -c opt //:skill_archive
mkdir -p output
cp bazel-bin/qualityprobe-cli-v0.1.0.tar.gz output/
```

首版 0.1.0 交付 Linux x86_64 GNU（glibc 2.34 或更新版本）环境的 CLI。将归档解压到空目录，在该目录按照 [skill 入口](../skills/qualityprobe-cli/SKILL.md) 运行 A/B 示例。发布验收包括单一顶层目录、二进制可执行，以及报告的数字、缺失项和退出状态。
