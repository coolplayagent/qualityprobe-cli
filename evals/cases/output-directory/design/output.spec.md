# CLI 输入与输出

来源为 into-markdown 0dfb1b1c30e4206b9fea8619f81ace151c7e9c35 的 docs/cli.md 第 76、111–113、124–125 行，原文节选在本次评测的 input.md。此表用于示范评审者复核后的交付物。

## 输入

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| OUT-01 | CLI | 多输入时必须指定输出目录。 |
| OUT-02 | CLI | 目录输入时必须指定输出目录。 |

## 输出控制

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| OUT-03 | CLI | 未指定输出格式时，输出 Markdown。 |
| OUT-04 | CLI | 单输入且未指定输出路径时，主产物写入 stdout。 |
| OUT-05 | CLI | -o 仅用于单输入。 |
| OUT-06 | CLI | 批量任务可用 --output-dir 选择输出目录。 |
| OUT-07 | CLI | 单输入也可使用 --output-dir。 |
| OUT-08 | CLI | 目标 name.ext 冲突且 name-1.ext 可用时，默认改名为 name-1.ext。 |
| OUT-09 | CLI | 文件冲突触发默认改名时发出 warning。 |
| OUT-10 | CLI | 文件冲突且选 error 时拒绝写入。 |
| OUT-11 | CLI | 文件冲突且选 overwrite 时临时文件使用相同目录。 |
| OUT-12 | CLI | 文件冲突且选 overwrite 时原子替换目标。 |
