---
name: functional-acceptance
description: 从已确认的功能清单推导可观察断言，用 Python 或已有原生测试验收真实实现，并复核通过率和触达率。
---

# 验收已确认的功能

缺少已校验的需求清单时，先按[开发补表流程](../SKILL.md#需求表尚未建立时)找到或建立需求表，导出并校验清单。

使用交接的设计路径 `design` 和本次 FE 的产物目录 `artifacts`（如 `.ai/qualityprobe/FE-123`），读取 `$artifacts/specs.tsv`。沿用默认工作区时，从 `.ai/qualityprobe/specs.tsv` 读取。对每个正式编号，从原文确定前置条件、可观察结果和一个会违反要求的实现。编号包含多个可独立验收的承诺时，交回清单编写者拆分并重新导出。含待定值的条目留给需求方确认。

- 从项目真实入口选择验证方式。固定边界写示例，多组输入都应成立的行为写 Hypothesis 属性测试。把断言预期从设计独立推导，给每个样本准备可重置的状态。
- 修复或重构涉及既有行为时，按[修复项与保留项](../references/change-baseline.md#修复前后分别要看到什么)冻结具名用例。有修复项和两个本地构建时，将修复编号传给 `challenge`，每个保留编号各加一个 `--preserve`。修复项看旧版业务断言失败、新版通过，保留项看相同具名用例在两侧均通过。纯重构只含保留项时，分别验收两个构建并按编号比较。向开发者交付每个编号的两侧结果、版本和证据路径。
- 在该产物目录的 `tests/` 中用 `@pytest.mark.spec("编号")` 关联用例，在测试主体中对实际产品结果写显式 `assert`。为没有外部入口的行为复用[具名原生测试证据](../references/native-junit.md)。入口不可达或没有验证手段时，保留规格并说明缺失原因。[断言与反例](../references/test-design.md)
- 用预编译 CLI 执行 `verify --design "$design" --artifacts "$artifacts"`，为按版本巡检留证时加 `--revision "$build_id"` 并填写实际被测构建标识。再用 `coverage --design "$design" --artifacts "$artifacts"` 复核同一批次。默认工作区可省略两条命令的 `--artifacts`。转测前把 FAIL 和 MISSING 逐项交给开发者，附编号、原文章节、失败用例或缺测原因、证据路径。属性失败时附可重放的输入。随后汇总通过率、触达率，单列 PENDING。
