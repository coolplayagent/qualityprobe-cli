# 设计评审 skill 自评

[首轮盲测报告](../docs/design-review-pilot.md)记录了两版各两次独立评审的结果。

在相同原文、提示、模型和预算下，比较两个 skill 版本能提取哪些行为、区分哪些设计分歧，以及哪些追问值得需求方花时间。命令使用 Python 3 标准库。每次运行评一个输入，保留逐案成绩和分母。

## 准备案例

| 样本入口 | 用途 |
|---|---|
| `cases/pickup/input.md` | 回归。已明确的领取状态和有待裁决的时间边界。 |
| `cases/reprint/input.md` | 回归。原文已规定连续点击的结果，专门观察多余追问和漏提结果。 |
| `cases/reconcile/input.md` | 探索。区分已承诺的可见结果、结清后再同步时的待决方案和合成缺陷。 |
| `cases/output-directory/input.md` | 首轮留出的真实案例，来源为 into-markdown 修复前的 CLI 设计。判分用 `key.json`，复核完成的派生表及原文映射见同目录 `design/` 与 `source-trace.tsv`。 |

公开样例用来校准工具和评审口径。要判断跨项目收益，另选未参与规则提炼的真实功能。掌握历史问题单的维护者先冻结原文和 `key.json`（提交版本或交由独立保管者保留摘要），再交任务。以公开题调出的新规则，应在其他未见案例上重新测量。

- `expected` 分别列每条来源承诺（confirmed）和可以区分的设计问题（question）。保留原文和人工依据。
- `suite` 取 regression 或 exploration；`origin` 标识 historical 或 synthetic。稳定的探索案例转入回归集时保留原版，记录评审确认的预期。
- `defects` 可选，每个独立缺陷填写唯一编号与触发条件及业务后果。只将实际问题单标为 historical。合成反例单独汇报。
- `input_sha256` 是 UTF-8 原文将 CRLF/CR 归一为 LF 的 SHA-256。可在仓库根目录运行 `python3 -c 'import sys; from evals.design_eval import text_digest; print(text_digest(sys.argv[1]))' <input.md>`。

## 冻结与揭盲

为两组创建独立会话及干净目录，将相同的 `input.md`、`task.md` 和各自版本的 skill 提供给作者。答题期间仅开放这些材料。避免向作者开放本仓库、真值、历史问题单或另一组输出。记录具体 skill 提交或包版本，记录模型、推理配置和每次预算。评 skill 版本时两组保持同等执行条件。普通评审组也可用同一任务格式记录。将答案填成 task.md 约定的 JSON，两个版本各做一次冻结。

```sh
case_dir=evals/cases/pickup
run=.ai/qualityprobe/evals/pickup
mkdir -p "$run"
python3 evals/design_eval.py freeze "$case_dir/input.md" "$run/A-answers.json" "$run/A.json" \
  --skill "$baseline_version" --model "$model" --budget "$budget"
python3 evals/design_eval.py freeze "$case_dir/input.md" "$run/B-answers.json" "$run/B.json" \
  --skill "$candidate_version" --model "$model" --budget "$budget"
```

默认提示为 `evals/task.md`。自定义共同提示时用 `--prompt FILE` 绑定其摘要。冻结文件使用独占创建。组织者在揭盲前独立保留冻结文件的 `sha256` 及运行记录。摘要能发现改动，环境隔离和揭盲顺序由组织者控制。

两份答案都冻结后，评审者用原文和真值逐行判断。可用 A/B 编号让评审者不知版本归属。以 A 为例，B 重复相同步骤。

```sh
python3 evals/design_eval.py reveal "$run/A.json" "$case_dir/key.json" > "$run/A-review.json"
# 填写刚生成的逐行裁决及复核人，再计分
python3 evals/design_eval.py score "$run/A.json" "$case_dir/key.json" "$run/A-review.json" > "$run/A-score.json"
python3 evals/design_eval.py compare "$run/A-score.json" "$run/B-score.json"
```

## 人工判分

按照相同触发条件、业务后果和原文位置判断语义等价，允许用不同语言描述同一结果。缺乏依据的强断言归入 unsupported；如果一句正确承诺还附加了原文没有的限制，不能整句得分。每行填 `reason`，保存具体引用或裁决理由。

| verdict | 使用时机 |
|---|---|
| match | 结果与一个或多个同类真值项等价，填写 expected 编号。把多条独立承诺合写会记录 merged_confirmed。 |
| duplicate | 同组其他行已表达相同结果或同一分歧，理由中写原行编号。 |
| unsupported | 擅自把一个预期、数值或方案写为来源已确定的承诺。 |
| irrelevant | 追问已被原文裁决、超出需求范围或无法区分业务结果。 |
| valid_extra | 真值遗漏的有效承诺或有效分歧，写依据，独立列出，此轮比较继续使用同一版真值。 |
| pending | 评审者证据不足，保留争议供需求方复核。 |

每个问题单匹配须同时说明触发条件与用户可见后果。匹配的行在 `defects` 填编号，已确定承诺和有效追问都可命中。每个缺陷只计一次。设计承诺命中、有效问题命中、已知缺陷命中各有自己的分母，分母为零时使用计数 0/0 表示该项无样本。保留未命中的编号和未预见的有效发现。

`reviewer` 填真实评审者标识，并注明是人还是 agent。人工复核填写实际分钟数；没有人工复核或未计时时填写 null。对缺少人工裁决的成绩标明暂定。比较报告显示“新版减旧版”的逐指标差异；拆开报告探索、回归和真实、合成案例。可以另用已确认规格编号走消费项目的 `challenge` 验证对应断言；本评测计量设计评审结果。

运行工具的回归测试：

```sh
python3 -m unittest discover -s evals -p 'test_*.py'
```
