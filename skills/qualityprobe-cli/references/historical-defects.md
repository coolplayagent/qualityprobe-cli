# 用历史缺陷检验审查与断言

选一个没有参与规则提炼的功能，保留修复前设计、只读的两个本地实现文件以及历史问题单。审查者只收到当时的设计。需要衡量 skill 的增益时，让普通评审组和 skill 组独立工作，使用相同的模型、输入和时间预算。所有本次生成的材料存入 `.ai/qualityprobe/`。

1. **揭盲前**，分别记录候选问题、原文位置、可区分的业务结果和复核耗时。把已经确认的行为交给断言作者。冻结候选和测试文件，记录版本或摘要。设计无法决定的预期继续列为待定。
2. **揭盲后**，让掌握问题单的人逐项判断候选是否指出同一触发条件和用户可见后果。分别报告命中的独立历史缺陷数 / 历史缺陷总数、重复追问、经裁决无关的追问、待裁决数和人工分钟数。新发现且有效的问题单列。保留两组原始记录。
3. **检验已确认的断言**，用同一份测试检查两个版本。下面的例子约定待测 Python 程序接收实付金额和申请金额，输出实际退款金额。测试只从 `QUALITYPROBE_TARGET` 取得入口，预期独立来自规格。在每次运行中重置数据。固定依赖、输入和属性测试随机配置，确认失败日志对应问题单中的业务行为。

`.ai/qualityprobe/tests/test_valid_refund.py` 可以写成：

```python
import os
import subprocess
import sys

import pytest


@pytest.mark.spec("REFUND-VALID")
def test_valid_request_returns_requested_amount():
    amount = subprocess.check_output(
        [sys.executable, os.environ["QUALITYPROBE_TARGET"], "100", "40"], text=True
    )
    assert int(amount) == 40
```

```sh
"$probe" challenge REFUND-VALID .ai/qualityprobe/design \
    .ai/qualityprobe/tests/test_valid_refund.py /path/to/before.py /path/to/after.py
```

两个目标可以是本地程序或脚本，测试应按其真实接口调用。CLI 复制单个自包含的测试文件，两次都运行同一副本，并记录两个目标文件的 SHA-256。测试中使用已安装的客户端或绝对路径访问共享资源。服务、数据库、导入的包及其他外部依赖由实验方固定。测试不能按目标文件名、版本或摘要选择断言。

目标规格在旧版至少一个具名断言失败、其余均有业务结论，新版相同用例全部通过，退出 0 并报告 `DISTINGUISHED`。两边全绿、被跳过、运行异常记为用例错误或用例集合不同，退出 1。收集失败、输入无效或两个文件内容相同，退出 2。每个完整实验的 `before/` 和 `after/` 都有独立归档；屏幕列出路径。例：将 `run` 指向其中一侧，用同一份设计重放。

```sh
"$probe" coverage "$run/specs.tsv" "$run/evidence.tsv" --design .ai/qualityprobe/design
```

按“旧版失败且新版通过的已确认缺陷数 / 尝试复现的已确认缺陷数”汇报，并保留失败输入和验收耗时。仅有合成错误实现时，把结果标为变异实验。一次实验说明这些断言在本次条件下的辨别能力，跨项目收益需要独立样本。
