# v0.2.0 功能验收

验收使用从 `output/qualityprobe-cli-v0.2.0.tar.gz` 解压的 Linux x86_64 CLI。本项目设计的 11 条规格通过验收。14 条规格与测试的绑定对应 9 个独立执行的用例，共享用例在同批次只运行一次。实时验证与从日志离线复核的逐行输出一致。[设计原文](specs/qualityprobe.spec.md) · [生成的规格清单](../tests/acceptance/specs.tsv) · [批准的测试计划](../tests/acceptance/plan.tsv) · [逐项证据](../output/acceptance-v0.2.0/evidence.tsv)

| 场景 | 观察结果 |
|---|---|
| 从已安装的 skill 运行随包示例 | 覆盖 1/2，报告给出 A 的通过日志，B 的计划断言为 unrecorded，退出 1。 |
| 修改清单中的文档、章节、编号、模块或描述，或者漏掉整份设计文档的条目 | 设计核对返回 2，指出缺失或不符的条目。 |
| 变更证据结果、模块、方法或测试名，删除日志或从计划中删除有证据的断言 | 复核返回 2；在已有通过项上增加一条没有证据的必需断言，覆盖退为 0/2，退出 1。 |
| 旧版 TSV、空证据、混合成功和失败、CRLF、非法字段 | 分别验证完整、缺失、失败和输入错误的输出及退出码。0.1.0 对字段中的裸回车曾报告通过，0.2.0 对同一输入返回 2 并定位至行。 |
| 独立 Rust/Bazel 项目的通过、属性失败、忽略与未匹配用例 | 覆盖 1/4，退出 1。属性测试缩减到 n = 17，另外两项分别显示 ignored 和 not-found。补齐并修正用例后为 4/4，退出 0。两批次均使用 coverage 离线复算。 |
| 目标构建失败 | verify 返回 2，该次目录没有可提交审核的 evidence.tsv。 |

从此仓库根目录运行以下命令，可检查原始设计并复核这次提交的正向证据：

```sh
install_dir=$(mktemp -d)
tar -xzf output/qualityprobe-cli-v0.2.0.tar.gz -C "$install_dir"
probe="$install_dir/qualityprobe-cli/bin/qualityprobe-cli"
"$probe" specs check docs/specs tests/acceptance/specs.tsv
"$probe" coverage tests/acceptance/specs.tsv output/acceptance-v0.2.0/evidence.tsv \
  --design docs/specs --plan tests/acceptance/plan.tsv
```

上表中的独立项目是专门构造的功能验收样例。证据包内有原始和修正后的 Rust 测试、设计、计划、两个批次的证据和日志。解压至空目录，在 `receipt/` 中执行 `"$probe" coverage specs.tsv before/evidence.tsv --design design --plan plan.tsv`，可复核 1/4；将路径改为 `after/evidence.tsv` 可复核 4/4。基线范围由选取的设计文件决定，审核人仍需从业务原文确认每项承诺都已列为需求。[独立项目与反例证据](../output/acceptance-v0.2.0/receipt-case.tar.gz)
