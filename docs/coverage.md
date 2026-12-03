# 规格、覆盖率与证据

一条规格可以绑定多个用例。默认每个具名用例的运行结果只归属于一个规格编号。一个结果绑定多个不同编号时，pytest 收集或 JUnit 导入返回 2 并指出用例。共享准备步骤可提取为 fixture 或按参数分别标记。使用 `verify --binding shared` 可将同一原生 testcase 的结果计入它实际验证的多个编号。复核按批次归档中的绑定模式计分，旧归档按原方式解释。[完整示例](quickstart.md)

## 1. 确定分母

已有确认需求表时直接读取。派生需求表放入 `.ai/qualityprobe/design/`，保留原文路径、版本和章节。标记 `<!-- qualityprobe:requirements -->` 单独成段，下一段紧跟表格。表头为「编号、模块、功能描述」或「ID、Module、Description」。编号在整个基线内唯一。把可以分别失败的行为拆开，例如「允许分批退款」和「累计金额有上限」各占一行。[项目自己的需求表](specs/qualityprobe.spec.md)

从消费项目根目录执行。这里及下文的 `$probe` 是本机 CLI 的绝对路径。

```sh
"$probe" specs export docs/specs --output .ai/qualityprobe/specs.tsv
"$probe" specs check docs/specs .ai/qualityprobe/specs.tsv
```

传入目录时，CLI 递归读取其中的 `*.spec.md`。传入文件时只读取该文件。`.ai/qualityprobe/specs.tsv` 保存编号、相对设计路径、完整章节、模块和功能描述。设计修改后重新导出，并复核受影响用例的预期。自由文本里遗漏的承诺需要在需求评审时补入表格。

### 云捷 Wiki 导出兼容性

`specs export` 遇到空标题（如独立一行的 `###`）会在标准错误标出文件、行号和原始标题，并沿用最近的有效标题。目录内只有说明、没有需求表的文档可与有需求表的文档并存。整个输入均无需求表或标记后缺表时仍返回 2。

标题和单元格边缘的 Unicode 空白（包括 NBSP）会被裁掉。标题标记和表格分隔行请保留 Markdown 要求的普通空格和分隔符。相对图片路径按原文保留，CLI 导出时不读取图片；若流程或约束只出现在图中，审查时按 Wiki 副本的位置打开图片，提取行为并标注来源。

编号以 `-Q` 结尾或描述含 `【待定` 的条目在报告中显示为 `PENDING`，单列在分母之外。已确认却没有可调用入口的规格仍在分母里。

## 2. 提供执行证据

| 证据来源 | 如何关联规格 | CLI 核对什么 |
|---|---|---|
| Python 固定示例或 Hypothesis 属性测试 | 在 pytest 测试上写 `@pytest.mark.spec("编号")`，在用例中对真实产品结果写显式 `assert` | 收集具名用例，记录业务断言、跳过及执行异常。只有准备动作的空用例会留下缺失项。 |
| 原生测试报告 | 在具名 JUnit testcase 的属性中提供 `spec_id`，在 suite 提供被测版本和执行前收集的用例数 | 逐条读结果，核对版本和收集数量。原生框架及 CI 负责保证实际执行的版本、范围和断言有效。[原生报告示例](../skills/qualityprobe-cli/references/native-junit.md) |

`verify --design docs/specs` 默认发现 `.ai/qualityprobe/tests/`，用 `--tests PATH` 可另选测试文件或目录。`QUALITYPROBE_PYTHON` 指定已装好依赖的解释器。导入原生证据时提供 `--junit report.xml --revision BUILD_ID`，其中 `BUILD_ID` 取自本次被测构建。可重复传入 `--junit`，也可以在同一次验收中同时使用两种来源。仅导入 XML 的项目无需安装 JUnit 或 Python。从原生测试任务生成并绑定一份报告，可参考 [Java、GoogleTest、Rust、Node.js](../skills/qualityprobe-cli/references/native-frameworks.md) 或 [Go / GoConvey](../skills/qualityprobe-cli/references/go-test.md) 的配方。

### 一个工作区验收多个 FE

例如将 `fe` 设为当前 FE 编号。每次使用对应目录的清单、测试、缓存和证据。也可以用 `--tests` 显式指定该 FE 的测试入口。

```sh
artifacts=".ai/qualityprobe/$fe"
design="$artifacts/design"
"$probe" specs export "$design" --output "$artifacts/specs.tsv"
"$probe" specs check "$design" "$artifacts/specs.tsv"
"$probe" verify --design "$design" --artifacts "$artifacts"
"$probe" coverage --design "$design" --artifacts "$artifacts"
```

报告中的 `Specs` 和 `Evidence` 给出实际清单与证据索引的绝对路径。默认工作区把路径写入标准错误，便于移动归档后逐字比较标准输出。输入校验失败时路径随诊断打印。缺陷实验也可在 `challenge` 命令末尾加 `--artifacts "$artifacts"`。

## 3. 解读报告

两个指标的分母都是已确认规格总数。**Coverage** 的分子是至少有一个关联断言且所有关联断言通过的规格数。**Reach** 的分子是至少有一个业务断言得到通过或失败结论的规格数。重复记录和属性测试的多个样本都按规格编号计数。

| 一条规格的执行结果 | 状态 | 计入 Coverage | 计入 Reach |
|---|---|---|---|
| 所有关联断言均通过 | PASS | 是 | 是 |
| 至少一个业务断言失败 | FAIL | 否 | 是 |
| 一个断言通过，另一个被跳过 | MISSING | 否 | 是 |
| 未绑定用例、全部跳过，或仅有执行异常 | MISSING | 否 | 否 |
| 候选或描述含待定值 | PENDING | 分母外 | 分母外 |

对 `FAIL`，先读报告里的设计章节，再打开用例和该批次的原始输出。Hypothesis 的缩减输入保存在 `pytest.log`。对 `MISSING`，检查是否绑定了正确编号、测试是否被跳过、是否真正断言了可观察结果。即使报告全绿，评审时仍应问「哪一种错误实现会让这个断言失败」。

pytest 的一个具名用例可以含多个子测试。任何业务断言失败都会使该规格显示 FAIL。若已有业务断言通过，随后跳过或发生执行异常，状态为 MISSING，仍计入 Reach。fixture 自身的断言属于准备步骤，即使用 `request.getfixturevalue()` 在测试体内请求 fixture，也遵循同一口径。

## 4. 复核同一次运行

`verify` 发布一次完整结果后，`.ai/qualityprobe/evidence.tsv` 指向批次目录及 `sources.tsv` 的 SHA-256。批次内有规格快照、版本标识、原始报告及文件摘要。运行了 Python 验收时还有 `pytest.xml` 和 `pytest.log`。未显式指定版本的 Python 现场运行以批次名标识。

```sh
"$probe" coverage --design docs/specs
```

要把本次验收交给同事，提供同版本 CLI、设计原文和保留相对路径的 `.ai/qualityprobe/`。复核历史批次时，可指定该批次的清单和索引，例如在已还原对应设计的目录中，将 `run` 设为实际的 `.ai/qualityprobe/runs/run-…` 路径后执行下面的命令。

```sh
"$probe" coverage "$run/specs.tsv" "$run/evidence.tsv" --design docs/specs
```

| 退出码 | 含义 | 下一步 |
|---|---|---|
| 0 | 所有已确认规格通过 | 保留报告和对应批次。 |
| 1 | 有失败或缺失，或尚无已确认规格（0/0） | 按编号处理缺陷、补测或确认候选项。 |
| 2 | 输入、工具或归档校验出错 | 读标准错误。常见原因是设计与清单不同步、原生报告版本不匹配、Python 收集失败或归档文件被改动。 |

退出码 1 也可以产生完整证据。采集或输入出错时，顶层索引仍指向上一次完整运行。校验和用于发现归档漂移，证据来源由产出方和版本化发布记录确认。

新工作区还没有规格清单和证据索引时，`coverage --design DESIGN` 可只读复核旧的 `.ai/specs.tsv` 与 `.ai/evidence.tsv`。两种布局共存时可显式传入旧批次的清单、索引及对应设计。开始新验收时导出到 `.ai/qualityprobe/specs.tsv`，当新测试目录尚未建立时，`verify` 仍可读取原有 `tests/qualityprobe/`。显式 `--tests` 优先于默认选择。新生成的测试和两种输入的运行产物均放在 `.ai/qualityprobe/`。

旧版两列无表头规格与三列自报证据仍可用 `coverage SPECS.tsv EVIDENCE.tsv` 汇总，报告会标出其来源。复核旧版 Bazel 归档时使用同版本 CLI。迁移到当前流程时从原始设计重新导出清单，给用例标注规格编号，再做一次现场验收。
