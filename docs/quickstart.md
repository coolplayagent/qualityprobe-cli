# 第一次验收：JSON 格式化命令

用 Python 自带的 `python -m json.tool` 作为待测程序。先验证合法输入格式化后能否保留数据，再验证命令是否拒绝非法输入。本例从命令行送入数据，并检查进程实际返回的内容和退出状态。

需要支持 `verify --tests` 的 qualityprobe-cli，以及可以创建虚拟环境的 Python 3。下文假设 `probe` 已设为 CLI 的绝对路径，在同一个终端中操作。使用发布包时，Linux x86_64 可设置 `probe="$HOME/.codex/skills/qualityprobe-cli/assets/linux-x86_64/qualityprobe-cli"`。其他平台按 skill 中的说明选择程序。[平台选择](../skills/qualityprobe-cli/SKILL.md#run-acceptance-in-a-consumer-project) · [最新发布包](https://github.com/coolplayagent/qualityprobe-cli/releases/latest) · [构建当前分支](acceptance.md#构建当前分支)

## 准备一个消费项目

在新的空目录中创建下面两个文件。后面的命令都从这个目录运行。

```text
.ai/qualityprobe/design/json.spec.md
.ai/qualityprobe/tests/test_json_cli.py
```

**规格文件** `.ai/qualityprobe/design/json.spec.md`。让每行只表达一个可独立判断的结果，表格前的标记用于 CLI 提取需求。请把代码块里的内容保存为 Markdown。

```markdown
# JSON 格式化命令

## 标准输入

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| JSON-01 | formatter | 格式化合法整数数组后，输出解析出的元素、顺序和重复次数与输入一致。 |
| JSON-02 | formatter | 标准输入是一段未闭合的 JSON 数组时，命令以非零状态退出。 |
```

**测试文件** `.ai/qualityprobe/tests/test_json_cli.py`。先只写第一条的属性测试。预期值来自送入程序的数组，测试会经过真实的命令行入口。

```python
import json
import subprocess
import sys

import pytest
from hypothesis import given, settings, strategies as st


def format_json(raw):
    return subprocess.run(
        [sys.executable, "-m", "json.tool"],
        input=raw, capture_output=True, text=True,
    )


@pytest.mark.spec("JSON-01")
@settings(max_examples=20, deadline=None)
@given(st.lists(st.integers(min_value=-100, max_value=100), max_size=12))
def test_preserves_array(values):
    result = format_json(json.dumps(values))
    assert result.returncode == 0, result.stderr
    assert json.loads(result.stdout) == values
```

## 跑第一次验收

Linux 或 WSL 下创建测试环境，指定 CLI 应调用的解释器，导出规格，再运行验收。

```sh
python3 -m venv .ai/qualityprobe/venv
export QUALITYPROBE_PYTHON="$PWD/.ai/qualityprobe/venv/bin/python"
"$QUALITYPROBE_PYTHON" -m pip install pytest hypothesis
"$probe" specs export .ai/qualityprobe/design --output .ai/qualityprobe/specs.tsv
"$probe" specs check .ai/qualityprobe/design .ai/qualityprobe/specs.tsv
"$probe" verify --design .ai/qualityprobe/design
```

Windows PowerShell 对应命令如下。将 `$probe` 设为包内适合本机架构的 `.exe` 绝对路径。[平台选择示例](../skills/qualityprobe-cli/SKILL.md#run-acceptance-in-a-consumer-project)

```powershell
python -m venv .ai/qualityprobe/venv
$env:QUALITYPROBE_PYTHON = (Resolve-Path .ai/qualityprobe/venv/Scripts/python.exe).Path
& $env:QUALITYPROBE_PYTHON -m pip install pytest hypothesis
& $probe specs export .ai/qualityprobe/design --output .ai/qualityprobe/specs.tsv
& $probe specs check .ai/qualityprobe/design .ai/qualityprobe/specs.tsv
& $probe verify --design .ai/qualityprobe/design
```

应看到 `Coverage: 1/2`、`Reach: 1/2`。JSON-01 显示 `PASS`，JSON-02 显示 `MISSING`。这里 `verify` 返回 **1** 是预期结果。第一条测试即使生成 20 组输入，也只验证了一个规格编号。

## 补齐第二条，再离线复核

把下面的用例追加到同一个 Python 文件。已知的一种非法输入就能检验这条退出行为。

```python
@pytest.mark.spec("JSON-02")
def test_rejects_unclosed_array():
    assert format_json("[1,").returncode != 0
```

只增加了测试，可以复用同一份规格清单。在 Linux 或 WSL 中运行下列命令，PowerShell 将命令开头的 `"$probe"` 换成 `& $probe`。

```sh
"$probe" verify --design .ai/qualityprobe/design
"$probe" coverage --design .ai/qualityprobe/design
```

两个命令都应返回 **0**，报告开头均为 `Coverage: 2/2`、`Reach: 2/2`。`verify` 执行测试，`coverage` 则读取上一次完整验收的归档。要追查一次失败或把同一次运行交给同事复核，参见[证据与退出码](coverage.md)。

## 固定下次必须运行的两条用例

在支持 `cases.plan.v1` 的 CLI 上，可以从刚完成的批次导出两行候选绑定。先查看内容，对照需求检查正常输入和未闭合数组两项都在。以下命令适用于首次练习的空目录。

```sh
work=.ai/qualityprobe
"$probe" cases export "$work/evidence.tsv" --output "$work/proposed.tsv"
cat "$work/proposed.tsv"
```

复核无误后另存清单，再按同一份设计执行。

```sh
work=.ai/qualityprobe
cp -n "$work/proposed.tsv" "$work/case-plan.tsv"
"$probe" verify --design "$work/design" --case-plan "$work/case-plan.tsv" --problems-only
"$probe" coverage --design "$work/design"
```

具名用例仍在时应看到 `Required bindings present: 2/2`。问题视图需要 `report.problems-only.v1`，省略此选项可直接看完整明细。想验证同一编号下缺一条用例会怎样，参见[退款示例](guardrails.md)。
