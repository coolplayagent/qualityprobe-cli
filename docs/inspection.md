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

有多次重跑时，选定具体批次的 `runs/run-…/evidence.tsv`。用 `inspect --evidence` 核对构建并用 [`coverage --evidence`](coverage.md#按固定批次索引复核) 回放同一索引。若遇到原文版本变化，单列尚未核实的新承诺。归档中已有规格的实测计数只能说明该版需求表内的结果。

## 核对设计与实现

本地 `capabilities` 包含 `inspect.implementation.v1` 时可启用。把本次设计对应的目标源码单独固定，检查部署配置、入口、调用方、状态写入和外部副作用。对已有完整需求表的项目同样执行。先让[实现检视者](../skills/qualityprobe-cli/agents/implementation-reviewer.md)独立盘点行为，再交给评审者对照原文和需求表判断。若实现描述了新的规则而设计没有依据，保留待决项，不擅自修改正式预期。

两份 UTF-8 TSV 使用制表符分列。每行的构建标识均与 `--revision` 相同。字段保留首尾空格，不能是空白或含控制字符。表头下可以暂时无行，巡检会据实列出缺口。以下来自[可运行的退款示例](../skills/qualityprobe-cli/references/implementation-review.md#a-passing-suite-misses-a-boundary-and-a-side-effect)。

1. 盘点表 `implementation.tsv` 的每行记录一个可独立观察的行为。编号在这份表内唯一。源码路径相对 `--code-root`，默认使用当前目录。行号从 1 起算，范围包含两端。摘录需在范围内某一行原样出现。

```tsv
revision	behavior_id	source	anchor	quote	observation
demo-1	B1	refund.py	L5	return "accepted"	金额小于 100 时接受
demo-1	B2	refund.py	L2-L3	return "rejected"	金额大于 100 时拒绝
demo-1	B3	refund.py	L2	if amount > 100:	金额等于 100 时接受
demo-1	B4	refund.py	L4	events.append("notify")	接受后追加通知
```

2. 映射表 `implementation-map.tsv` 给每个已评审行为一项归属。同一规格可对应多个行为。这里刻意保留 B4 未归属。

```tsv
revision	behavior_id	disposition	target
demo-1	B1	aligned	REF-01
demo-1	B2	aligned	REF-02
demo-1	B3	conflict	REF-02
```

```sh
"$probe" inspect "$before" "$current" --revision "$revision" --evidence "$evidence" \
  --implementation "$work/implementation.tsv" --mapping "$work/implementation-map.tsv" \
  --code-root "$code_root" --problems-only
```

`evidence` 为本次固定索引，`code_root` 为目标源码根目录。可叠加 `--case-plan` 和裁决选项。省略两份输入时沿用原巡检口径。

| 观察或缺口 | 报告与处理 |
|---|---|
| `aligned` 与正式编号相符 | 完整报告列出实现依据。问题视图省略该行。 |
| `conflict` 违反正式预期 | `IMPLEMENTATION_CONFLICT` 给出代码位置、观察结果、设计位置和预期。按最小反例补测。 |
| `pending` 对应当前待决编号 | `IMPLEMENTATION_PENDING` 需裁决。单独存在且无关联行为的待决规格仍按原规则单列。 |
| `excluded` 明确排除 | 在 target 填写范围依据，`IMPLEMENTATION_EXCLUDED` 保留理由供核实。 |
| 正式编号没有实现依据 | `MISSING_IMPLEMENTATION` 列出编号和预期。复查是否漏查实现路径。 |
| 盘点表有行为，映射表无对应行 | `UNMAPPED_BEHAVIOR` 列出具体位置与行为，复查原文是否漏列承诺。 |

`Implementation links` 按关联到 aligned 或 conflict 的正式编号去重，分母为当前全部正式编号。`Mapped behaviors` 统计已有处置的行为占全部盘点行为的比例，含待决和排除。二者均衡量核对范围。示例中的 2/2 和 3/4 仍有 B3 冲突和 B4 未归属。任何冲突、关联待决、缺少实现依据或未归属都会令巡检退出 1。实测 Coverage、Reach 仍由匹配批次的断言决定。

CLI 验证给定的行号、摘录、编号、状态和归属完整性。行为的语义、排除理由和代码对应的真实构建由评审者核实。未盘点的分支或摘录以外的变化可能漏检。将两份表、代码版本、巡检报告与固定批次一同保存，复核时显式指定同一组输入。它们独立于验收归档。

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

删除、转候选、改写已有正式预期时，缺少出处会显示 `decision_ref NEEDS_REVIEW`。默认情况下，此标记提醒评审追溯原裁决，巡检退出码只反映目标构建的功能验收及证据状态。已登记的出处内容由评审核实。

## 把裁决出处作为巡检条件

当项目要求对移除正式编号、退回待决、改写正式预期提供出处时，加 `--require-decisions`。报告按这些变更统计 `Required decision references`。缺少出处或填入占位符 `NEEDS_REVIEW` 时逐项提示，并返回 1。证据匹配时仍报告实测 Coverage、Reach。没有这些变更时无需裁决文件，0/0 表示没有适用变更。新增、候选转正、单纯迁移章节或模块不要求出处。此选项只核对出处字段，未核实裁决内容或批准人。能力编号为 `inspect.require-decisions.v1`。

```sh
"$probe" inspect "$before" "$current" --revision "$revision" \
  --evidence "$work/evidence.tsv" --case-plan "$work/case-plan.tsv" \
  --require-decisions --decisions "$work/decisions.tsv" --problems-only
```

已冻结[必测清单](guardrails.md)时用 `--case-plan` 与归档核对。没有预定范围时省略该选项。长报告可用 `--problems-only` 隐藏 PASS 明细，变更与裁决、问题编号、待决项和计数保持可见。

## 证据与退出码

`--evidence` 默认为 `.ai/qualityprobe/evidence.tsv`。可显式指定某个 FE 的索引或归档批次中的 `evidence.tsv`。CLI 校验归档清单、校验和及原始报告，用归档内的版本和规格与目标版本、当前设计逐字段核对。

| 退出码 | 巡检结果 |
|---|---|
| 0 | 目标构建、基线和归档对应，存在正式规格且全部通过，显式要求的清单、裁决出处及实现检视均符合。 |
| 1 | 有正式项 FAIL 或 MISSING、无正式项，或缺少匹配的目标证据。`NO_EVIDENCE` 表示指定的索引不存在。`REVISION_MISMATCH` 表示构建编号不符。`BASELINE_MISMATCH` 表示归档与当前设计不符。`CASE_PLAN_MISMATCH` 表示指定必测范围与归档不符。以上四种情况下列出本次仍缺复验的正式编号。启用 `--require-decisions` 后，缺少必要裁决出处也返回 1。启用实现检视时，未解决的实现缺口也返回 1。 |
| 2 | 输入无效、归档损坏或校验失败。实现检视参数不全、标识重复、版本或编号错误、摘录漂移及代码路径越界也属于输入错误。诊断提供出错路径或原因。 |

当前候选单列 PENDING。可按历史基线、原构建编号及其归档索引再次巡检。直接使用 `coverage` 仍按原有口径离线复核单个批次。
