# 发布验收

GitHub Actions 在版本标签上运行 Bazel 测试，构建并解压 skill。它在项目根目录根据[功能设计](specs/qualityprobe.spec.md)生成 `.ai/specs.tsv`，使用[仓库的验收计划](../tests/acceptance/plan.tsv)运行真实测试，再比较现场执行和离线复核的报告。只有两个结果一致且全部通过，才发布该版本。

从本项目根目录可复现构建验收。`probe` 指向已解压的 `qualityprobe-cli/bin/qualityprobe-cli`。

```sh
"$probe" specs export docs/specs --output .ai/specs.tsv
cp tests/acceptance/plan.tsv .ai/plan.tsv
"$probe" verify --design docs/specs
"$probe" coverage --design docs/specs
```

[GitHub Pages](https://stevetdp.github.io/qualityprobe-cli/) 提供当前版本的逐项报告、skill 包和证据包入口。[Releases](https://github.com/stevetdp/qualityprobe-cli/releases) 保存各版本的归档和 SHA256SUMS。证据包含设计原文、规格清单、绑定计划、逐项结果与日志；在证据包解压目录运行 `"$probe" coverage --design docs/specs` 即可离线复核。
