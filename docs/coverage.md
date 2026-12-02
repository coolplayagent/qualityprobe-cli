# 功能规格验收与证据复核

## 从设计到验收

在设计章节的三列需求表前单独放置 `<!-- qualityprobe:requirements -->`。表头为「编号、模块、功能描述」或「ID、Module、Description」。每条行为可独立判定，编号在设计基线内唯一。目录输入读取所有 `*.spec.md`，也可传入一个 Markdown 文件。CLI 从表格导出编号、相对路径、完整章节、模块和行为，逐字段校对。需求评审负责确认正文中承诺的行为已经列入清单。

```sh
qualityprobe-cli specs export docs/specs --output .ai/specs.tsv
qualityprobe-cli specs check docs/specs .ai/specs.tsv
qualityprobe-cli verify --design docs/specs
qualityprobe-cli coverage --design docs/specs
```

把 pytest 用例放在消费项目的 `tests/qualityprobe/`，用 `@pytest.mark.spec("编号")` 绑定真实断言。用 `--tests` 可指定其他目录或文件，`QUALITYPROBE_PYTHON` 可指定包含 pytest 和 Hypothesis 的解释器。默认目录不存在时仅审核所提供的原生证据。无测试的规格仍会列出。项目也可导入当前构建的具名 JUnit 结果，见[原生报告约定](../skills/qualityprobe-cli/references/native-junit.md)。

## 规格通过率与触达率

分母始终为基线中的全部已确认规格。`-Q` 后缀或描述含 `【待定` 的条目显示为 PENDING，确认后重新导出清单。若没有已确认项，两个计数都为 0/0，结束状态为未完成。

| 指标 | 分子 |
|---|---|
| Coverage | 至少有一个关联断言且所有关联断言通过的规格数 |
| Reach | 有一个或多个业务断言实际通过或失败的规格数 |

Python 验收在测试主体中观察 pytest 重写的显式 `assert`。空用例或只有准备动作会列为缺失。若使用辅助库验证结果，请在测试主体断言其可观察输出；原生报告的断言有效性由产出测试的项目核实。业务断言失败显示 FAIL，优先于缺失。无用例、跳过或执行异常显示 MISSING。通过和跳过并存时，规格已经触达，仍缺完整通过证据。共享用例以及属性测试生成的多个样本均按规格去重。报告逐条列出章节、具名用例及证据来源。全部通过返回 0，失败、缺失或尚无已确认项返回 1，输入错误、采集失败或证据不一致返回 2。

## 运行归档与复核

`.ai/evidence.tsv` 原子指向一次完整验收的目录及其来源清单的 SHA-256。每批在 `.ai/runs/` 中保存规格快照、版本、实际收集的具名用例结果、原生 XML、pytest 控制台输出及文件摘要。没有显式指定版本时，Python 现场验收以独立运行批次标识。打开批次中的 `pytest.log` 查看 Hypothesis 的缩减反例。失败或缺失是可报告的结果。采集过程出错保留上一批可复核证据。

离线复核从同一归档重新读原始结果，校验文件摘要及规格快照。复核单个历史批次可使用 `coverage SPECS.tsv RUN/evidence.tsv --design DESIGN` 并提供对应版本设计。摘要用于发现归档漂移。发布时用版本化证据包及其校验和标识来源。

旧版无表头的两列规格和三列证据仍可用 `coverage SPECS.tsv EVIDENCE.tsv` 汇总，报告明确注明自报证据。旧版本的 Bazel 运行归档用对应版本 CLI 复核。迁移项目时从原始设计重新导出清单，为测试本身标注规格编号并生成新的执行证据。
