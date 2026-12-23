# 设计评审 skill 自评

[首轮盲测报告](../docs/design-review-pilot.md)记录了两版各两次独立评审的结果。

在相同原文、提示、模型和预算下，比较两个 skill 版本能提取哪些行为、区分哪些设计分歧，以及哪些追问值得需求方花时间。命令使用 Python 3 标准库。每次运行评一个输入，保留逐案成绩和分母。

[队列转交](cases/transfer/)是合成场景。目标队列不存在是一项待决问题，已说明的合作方拒绝行为作为对照。已公开的题用于回归，估计跨项目效果要另留样本。[本轮观察和局限](../docs/design-review-pilot.md#指定目标的前置条件复查)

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

揭盲生成的评审表中只填写评审人、用时和逐行的裁决、依据与命中编号。原答卷、出处、类别、参考条目和缺陷文字要保持原样。`score` 会与冻结文件逐行核对。判据有遗漏时用 `valid_extra` 标出，修订后的判据留给新一轮。读取时拒绝同一对象中的重复 JSON 键。比较时校验版本以外的试验条件及样本来源，判分仍需语义复核。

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


## 执行层的复核

设计评审与运行证据分开计分。可用[冻结测试](witnesses/native_result.py)检查两个本地 CLI 的 JUnit 结果判定。把 `before`、`after` 设为两个可执行文件的绝对路径，`probe` 指向具有 `challenge.preserve.v1` 的 CLI。以下对照以修复前会接收无结果节点的异常记录、修复后拒绝为预期。

```sh
"$probe" challenge NATIVE-03 docs/specs evals/witnesses/native_result.py \
  "$before" "$after" --preserve RUN-02 --artifacts .ai/qualityprobe/contrast
```

预期为 `DISTINGUISHED NATIVE-03` 和 `PRESERVED RUN-02`。查看两侧日志，核实四个异常输入确实触发旧版验收断言失败，三种正常完成写法与错误构建拒绝规则在两侧均保持。单个实验只绑定两个编号，以项目整份设计回放时，其他编号会显示缺测。两个目标已经都包含修复时不应报告成功区分。[性能对照方法](../docs/performance.md)

## 属性测试的误判和性能

[冻结的属性验收](witnesses/property_results.py)可以复核提交 `68e9666` 上的两类问题。生成数据时的自检通过和失败都不能充当业务结果。静默执行的属性失败也应保留最终输入。使用同一个消费项目脚本，通过 `QUALITYPROBE_TARGET` 选择 CLI。两侧还要保持普通占位断言和真实比较的原有判定。以下变量指向本机解压的两份 CLI，`after` 指向支持属性采集的构建。用包含 pytest 与 Hypothesis 的解释器运行。

```sh
for id in RUN-03 RUN-01; do
  "$after" challenge "$id" docs/specs evals/witnesses/property_results.py \
    "$before" "$after" --preserve RUN-08 --artifacts .ai/qualityprobe/contrast
done
```

预期两次都能区分新旧实现，并保留 RUN-08。打开两侧的 `pytest.log`，核对旧侧失败位置是生成器结果分类或缺少 `amount=721`。另用[等工作量脚本](benchmark_properties.py)测量短属性、多步比较和反例缩减。脚本逐次比对参数及断言次数，核对每份固定批次的离线报告。复跑说明和环境见[性能测量](../docs/performance.md)。

## 交错读写验收批次

用[并发检查脚本](publication_check.py)验证多次验收的批次归属。使用支持 `verify.run-evidence.v1`、`coverage.evidence.v1` 和 `cases.plan.v1` 的 CLI，`probe` 为程序绝对路径。Python 只需标准库。

```sh
mkdir -p .ai/qualityprobe
python3 evals/publication_check.py --jobs 12 --repeat 50 "$probe" > .ai/qualityprobe/publications.json
```

脚本先写一个有效批次，再用同一份只读规格清单、同一个构建编号和不同的原生报告交错读写。每组有正常通过、业务失败、必测用例缺席、执行异常、报告构建过期五种情况。最后一种必须拒绝发布。期间读取最新索引应得到某一完整结果。全部完成后，按每次调用给出的固定索引逐一复核现场报告、退出码及导出清单，检查缺席义务仍在。上例预期 251 次写入尝试中有 201 次完整发布、50 次输入拒绝。每提交三次写入请求就安排一次读取，全部写入结束后再读一次，共读取最新索引 84 次。

结果 JSON 记录批次相对路径及报告摘要。默认成功后清除临时项目。需要保留全部归档时加 `--keep`，失败会自动保留并在标准错误给出目录。此实验使用隔离的测试输入，未覆盖共享 pytest 缓存、改写设计或多个进程同时更新同一份原生报告的情形。
