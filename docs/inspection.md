# 按设计基线与目标构建巡检

从消费项目根目录运行 `inspect`。准备上次与本次的两份设计 Markdown（或设计目录），以及实际待转测的构建编号。CLI 列出两版已确认规格数量、发生变化的编号、前后预期和原文章节，再离线核验目标构建的验收证据。能力编号为 `inspect.baseline.v1`。

```sh
work=.ai/qualityprobe/FE-42
before="$work/previous/design"
current="$work/design"
revision=build-42
"$probe" specs export "$current" --output "$work/specs.tsv"
"$probe" verify --design "$current" --artifacts "$work" --revision "$revision"
"$probe" inspect "$before" "$current" --revision "$revision" \
  --evidence "$work/evidence.tsv"
```

采集时从目标构建的真实入口运行。传给 `inspect` 的构建编号应取自待转测制品或构建系统。普通 pytest 批次在省略 `verify --revision` 时使用运行目录名，无法与制品构建编号匹配。原生 JUnit 导入时，继续用 `verify --junit ... --revision ...` 核对原始报告。新基线只有部分断言通过时，仍可用 `inspect` 复核刚生成的完整批次。

## 阅读基线差异

| 差异 | 如何阅读 |
|---|---|
| `ADDED`、`CONFIRMED` | 增加了编号，或候选转为正式规格。检查正式编号在目标构建中的逐项结果。 |
| `REMOVED` | 旧编号退出基线。删除正式编号会改变分母，可在差异行列出裁决出处。 |
| `TO_PENDING` | 旧正式编号改为候选，或预期包含 `【待定`。核对从本次验收分母移出的依据。 |
| `EXPECTATION_CHANGED` | 同编号的预期文字变化。报告保留两个版本的原文和位置，交由评审确认其业务含义。 |
| `ID_CHANGED` | 使用约定后缀改名后两侧仍是待决状态。 |

优先按相同编号配对。对于剩余条目，用 `ID` 与 `ID-Q` 配对；其他重命名显示为旧编号删除、新编号增加。只调整章节或模块的位置不会产生功能预期变化。巡检按所有当前正式编号核对复验结果。

可选的 `--decisions` 接收与这两版基线对应的 UTF-8 TSV，表头和列间使用制表符。每条出处应能定位到相应裁决，例如需求工单及段落。使用报告中变更行显示的编号，删除用旧编号，转候选用当前编号。

```tsv
spec_id	decision_ref
EXP-04	FE-42 第 2 节，确认移除旧导出格式
EXP-07-Q	FE-42 审核记录第 3 条，兼容期行为留待裁决
```

删除、转候选、改写已有正式预期时，缺少出处会显示 `decision_ref NEEDS_REVIEW`。此标记提醒评审追溯原裁决，巡检退出码只反映目标构建的功能验收及证据状态。已登记的出处内容由评审核实。

## 证据与退出码

`--evidence` 默认为 `.ai/qualityprobe/evidence.tsv`。可显式指定某个 FE 的索引或归档批次中的 `evidence.tsv`。CLI 校验归档清单、校验和及原始报告，用归档内的版本和规格与目标版本、当前设计逐字段核对。

| 退出码 | 巡检结果 |
|---|---|
| 0 | 目标构建、基线和归档对应，存在正式规格且全部通过。 |
| 1 | 有正式项 FAIL 或 MISSING、无正式项，或缺少匹配的目标证据。`NO_EVIDENCE` 表示指定的索引不存在。`REVISION_MISMATCH` 表示构建编号不符。`BASELINE_MISMATCH` 表示归档与当前设计不符。这三种情况下列出本次仍缺复验的正式编号。 |
| 2 | 输入无效、归档损坏或校验失败。诊断提供出错路径或原因。 |

当前候选单列 PENDING。可按历史基线、原构建编号及其归档索引再次巡检。直接使用 `coverage` 仍按原有口径离线复核单个批次。
