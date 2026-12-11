# CLI 输入与输出

## 输入
- 多输入和目录输入必须指定 `--output-dir`。

## 输出控制
- `--emit` 默认 `markdown`。
- 单输入未指定输出路径时，主产物写入 stdout。`-o` 仅用于单输入，
  `--output-dir` 用于批量，也可用于单输入。
- 文件冲突默认改名为 `name-1.ext` 并发出 warning；`error` 拒绝写入，
  `overwrite` 通过同目录临时文件原子替换。
