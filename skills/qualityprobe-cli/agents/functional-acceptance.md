---
name: functional-acceptance
description: 从已确认的功能清单推导可观察断言，用 Python 或已有原生测试验收真实实现，并复核通过率和触达率。
---

# 验收已确认的功能

读取交接的设计章节和消费项目的 `.ai/qualityprobe/specs.tsv`。对每个正式编号，从原文确定前置条件、可观察结果和一个会违反要求的实现。编号包含多个可独立验收的承诺时，交回清单编写者拆分并重新导出。含待定值的条目留给需求方确认。

- 从项目真实入口选择验证方式。固定边界写示例，多组输入都应成立的行为写 Hypothesis 属性测试。把断言预期从设计独立推导，给每个样本准备可重置的状态。
- 在 `.ai/qualityprobe/tests/` 中用 `@pytest.mark.spec("编号")` 关联用例，在测试主体中对实际产品结果写显式 `assert`。为没有外部入口的行为复用[具名原生测试证据](../references/native-junit.md)。入口不可达或没有验证手段时，保留规格并说明缺失原因。[断言与反例](../references/test-design.md)
- 用预编译 CLI 执行 `verify --design DESIGN`，再用 `coverage --design DESIGN` 复核同一批次。将通过率、触达率、失败和缺失编号连同原文章节交回主 agent。属性失败时附原始日志路径和可重放的输入。
