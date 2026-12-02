# 发布验收

GitHub Actions 在四个原生 runner 上使用 Bazel 构建 CLI，分别运行设计校对、缺失项复核和具名属性测试，并比对现场报告和离线报告。汇总任务检查归档中每个文件的 CPU 架构及其与已验收产物的字节一致性。它在项目根目录根据[功能设计](specs/qualityprobe.spec.md)生成 `.ai/specs.tsv`，通过已安装的二进制执行[Python 验收用例](../tests/qualityprobe/test_acceptance.py)，再比较现场执行和离线复核的报告。只有两个结果一致且全部通过，才发布该版本。

从本项目根目录可复现下列验收。Linux 使用安装包的 `qualityprobe-cli/bin/qualityprobe-cli` 启动器，Windows 使用对应的 `assets/windows-x86_64/qualityprobe-cli.exe` 或 `assets/windows-aarch64/qualityprobe-cli.exe`。

```sh
"$probe" specs export docs/specs --output .ai/specs.tsv
export QUALITYPROBE_CLI="$binary"  # 已解压的本机原生二进制绝对路径
export QUALITYPROBE_PYTHON="$python"  # 已安装 pytest 和 Hypothesis 的解释器绝对路径
"$probe" verify --design docs/specs
"$probe" coverage --design docs/specs
```

[GitHub Pages](https://stevetdp.github.io/qualityprobe-cli/) 提供当前版本的逐项报告、skill 包和证据包入口。[Releases](https://github.com/stevetdp/qualityprobe-cli/releases) 保存各版本的归档和 SHA256SUMS。证据包含设计原文、规格清单、逐项结果、原始报告与日志；在证据包解压目录运行 `"$probe" coverage --design docs/specs` 即可离线复核。
