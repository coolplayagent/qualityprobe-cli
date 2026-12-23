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

`specs export --output` 拒绝覆盖本次读入的设计原文，包括扫描目录时读到的无需求表文档。例如，`specs export docs --output docs/a.spec.md` 会在 `docs/a.spec.md` 已被读入时返回 2，保留原文。可以将清单写入同目录下的 `specs.tsv`。

`specs trace` 可定位原文摘录。复用一轮已审核的设计时，可按[原文指纹](../skills/qualityprobe-cli/references/source-review.md#pin-the-reviewed-sources)另存 `source-lock.tsv`，用 `--check-lock` 发现引文以外的变化。新出现但从未登记的文档需要按目录另查。

### 云捷 Wiki 导出兼容性

`specs export` 遇到空标题（如独立一行的 `###`）会在标准错误标出文件、行号和原始标题，并沿用最近的有效标题。目录内只有说明、没有需求表的文档可与有需求表的文档并存。整个输入均无需求表或标记后缺表时仍返回 2。

标题和单元格边缘的 Unicode 空白（包括 NBSP）会被裁掉。来源文档的相对路径按原样保留，文件名前导空格会影响基线匹配。标题标记和表格分隔行请保留 Markdown 要求的普通空格和分隔符。相对图片路径按原文保留，CLI 导出时不读取图片；若流程或约束只出现在图中，审查时按 Wiki 副本的位置打开图片，提取行为并标注来源。

编号以 `-Q` 结尾或描述含 `【待定` 的条目在报告中显示为 `PENDING`，单列在分母之外。已确认却没有可调用入口的规格仍在分母里。

## 2. 提供执行证据

| 证据来源 | 如何关联规格 | CLI 核对什么 |
|---|---|---|
| Python 固定示例或 Hypothesis 属性测试 | 在 pytest 测试上写 `@pytest.mark.spec("编号")`，在用例中对真实产品结果写显式 `assert` | 收集具名用例，记录业务断言、跳过及执行异常。只有准备动作的空用例会留下缺失项。 |
| 原生测试报告 | 在具名 JUnit testcase 的属性中提供 `spec_id`，在 suite 提供被测版本和执行前收集的用例数 | 逐条读结果，核对版本和收集数量。原生框架及 CI 负责保证实际执行的版本、范围和断言有效。[原生报告示例](../skills/qualityprobe-cli/references/native-junit.md) |

`verify --design docs/specs` 默认发现 `.ai/qualityprobe/tests/`，用 `--tests PATH` 可另选测试文件或目录。`QUALITYPROBE_PYTHON` 指定已装好依赖的解释器。导入原生证据时提供 `--junit report.xml --revision BUILD_ID`，其中 `BUILD_ID` 取自本次被测构建。可重复传入 `--junit`，也可以在同一次验收中同时使用两种来源。仅导入 XML 的项目无需安装 JUnit 或 Python。从原生测试任务生成并绑定一份报告，可参考 [Java、GoogleTest、Rust、Node.js](../skills/qualityprobe-cli/references/native-frameworks.md) 或 [Go / GoConvey](../skills/qualityprobe-cli/references/go-test.md) 的配方。

一份报告可以声明完整收集了 2 条用例，却少了历史上必须执行的第 3 条。在验收前按[必测清单](guardrails.md)确定用例身份，用 `verify --case-plan FILE` 发现漏跑、改绑和缺失的参数。现场验收、回放与巡检均列出缺席绑定。

### 核对属性测试的输入和结果

使用 `capabilities --format json` 检查本机支持的能力。`verify.hypothesis.v1` 对 pytest 直接收集的 `@given` 用例逐次检查。`verify.probe-example.v1` 允许在用例上写 `@pytest.mark.probe_example("at limit", amount=100)`，为这个具名用例增加需要实际比较的显式样本。它可补足生成器遗漏的设计边界。生成与缩减仍由 Hypothesis 完成。[随包的退款示例和复跑步骤](../skills/qualityprobe-cli/references/property-testing.md)

| 报告字段 | 含义 |
|---|---|
| `property` | 按完整 pytest 节点显示 `checked` 和 `unchecked`。只数正常返回的调用，分别表示观察到有效通过断言和缺少此类断言。探索和缩减中的重复调用可能重复计入。 |
| `unchecked` | 首次发现缺少断言的输入。即使另一输入已通过，这个节点也不能整体通过。 |
| `example` | 逐个列出具名输入、参数和 PASS、FAIL 或 MISSING。关闭显式阶段、跳过、过滤掉必测值或未完成比较时会留下缺口。 |
| `counterexample`、`assertion` | 最终业务失败对应的输入和断言差异。多个最终失败分别列出。失败、执行异常和被丢弃的尝试都不计入正常返回次数。 |
| `rechecked` | `challenge` 的新版本在相同具名用例中核验通过的旧反例输入数，按带类型的参数去重。 |

生成策略中的自检、被 `assume` 丢弃的样本和产品内部断言不能单独贡献业务触达。生成异常会显示 `error`。同一规格若有成功比较和缺口，结果为 MISSING 且已触达。业务失败仍优先，缺口也会列出。样本、缩减尝试与具名输入不会增加规格或必测绑定数。原生 JUnit 和没有这些字段的早期批次沿用原判定方式。

每个 `probe_example` 在同一节点内需要唯一、非空且可打印的名称，以及全部生成参数的名字和值。无需传入 fixture、`self` 或 pytest 参数。声明错误时执行前返回 2，保留已有完整批次。普通 pytest 和旧 CLI 不会替你注入该值，可另用 `@example` 或独立的具名测试。清单按节点核对，删掉标记需要在代码审查时发现。需要单独冻结的边界应列为独立节点。

`challenge.counterexamples.v1` 会在新版本对目标编号的同名节点补验旧版可重建的反例。两侧随机值不同可能让同一错误看似已修复。若无法重建或核验原输入，会点名 `UNVERIFIED_COUNTEREXAMPLE` 并返回 1。旧反例在新版仍然失败时也不能区分两版。离线 `coverage` 和 `inspect` 只复核所选批次，不能代替新构建的实际执行。

快照取自测试体修改参数之前，支持 `None`、布尔值、整数、有限浮点数、UTF-8 字符串、字节串以及这些值组成的列表、元组和字典。深度最多 16，值数最多 2,048，编码后的参数最多 16 KiB。自定义对象、共享可变容器、交互式 `st.data()` 等超出范围时尽量保留可读线索。显示字段最多 512 个字符。使用合成数据，避免把敏感参数带入 `pytest.xml`、`pytest.log` 和报告。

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

两个指标的分母都是已确认规格总数。**Coverage** 的分子是至少有一个关联断言且所有关联断言通过、无缺席必测绑定的规格数。**Reach** 的分子是至少有一个业务断言得到通过或失败结论的规格数。重复记录和属性测试的多个样本都按规格编号计数。

| 一条规格的执行结果 | 状态 | 计入 Coverage | 计入 Reach |
|---|---|---|---|
| 至少一个关联断言，全部通过且无必测缺席 | PASS | 是 | 是 |
| 至少一个业务断言失败 | FAIL | 否 | 是 |
| 一个断言通过，另一个被跳过或缺少另一条必测绑定 | MISSING | 否 | 是 |
| 未绑定用例、全部跳过，或仅有执行异常 | MISSING | 否 | 否 |
| 候选或描述含待定值 | PENDING | 分母外 | 分母外 |

对 `FAIL`，先读报告里的设计章节、反例和断言差异，再打开用例和该批次的 `pytest.log`。对 `MISSING`，检查是否绑定了正确编号、测试是否被跳过、是否真正断言了可观察结果。即使报告全绿，评审时仍应问「哪一种错误实现会让这个断言失败」。

在用例模块里显式比较调用结果。产品模块内部断言、准备阶段自检、成功的字面常量断言都不能单独证明通过。测试模块内直接调用的 `pytest.fail` 和落空的 `pytest.raises`、`pytest.warns` 按断言失败处理。预期异常的成功路径仍需显式核对业务字段。原生报告的结果属性限制见[JUnit 约定](../skills/qualityprobe-cli/references/native-junit.md)。

pytest 的一个具名用例可以含多个子测试。任何业务断言失败都会使该规格显示 FAIL。若已有业务断言通过，随后跳过或发生执行异常，状态为 MISSING，仍计入 Reach。fixture 自身的断言属于准备步骤，即使用 `request.getfixturevalue()` 在测试体内请求 fixture，也遵循同一口径。

大批次可给 `verify`、`coverage`、`inspect` 加 `--problems-only`。只省去 PASS 规格及其明细，保留 FAIL、MISSING、PENDING、计数和退出码，不改变归档。再次使用完整 `coverage` 可恢复全部细节。能力编号为 `report.problems-only.v1`。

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

### 按固定批次索引复核

支持 `verify.run-evidence.v1` 时，`verify` 发布完整结果（退出 0 或 1）后，在标准错误单列 `Run evidence: runs/run-…/evidence.tsv`。该路径相对于本次产物目录，默认是 `.ai/qualityprobe/`，指定 `--artifacts` 时以指定目录为准。它来自本次创建的批次，即使同一设计、同一构建连续或并发验收，也能找到这次调用的结果。输入或采集失败时不提供新路径。标准输出沿用原有报告格式。

保存本次调用的标准错误，将 `Run evidence` 后的相对路径接到产物目录下。顶层 `Evidence` 指针可被后续完整批次替换。不同任务仍应隔离设计、清单、缓存和测试环境。这个路径只解决定位本批归档的问题。

如果拿到的是已选批次的 `evidence.tsv`，可把同一路径传给 `coverage` 和 `inspect`。两者都从索引指向的归档读取规格快照，核对提供的设计，不读取当前工作区的顶层清单或最新结果。用固定批次路径可以避免下一次验收移动顶层指针。能力编号为 `coverage.evidence.v1`。

```sh
evidence="$run/evidence.tsv"
"$probe" coverage --design "$design" --evidence "$evidence"
"$probe" inspect "$before_design" "$design" --revision "$build_id" --evidence "$evidence"
```

`coverage --evidence` 只读复核指定批次，保留现场逐项判定和退出码。与默认报告相同，标准错误标明所用清单及证据路径。它要求 `--design`，不能与 `--artifacts` 或两个位置参数合用。索引缺失、归档损坏、设计不符或传入自报证据时返回 2，不回退到其他批次。`inspect` 另行判断目标构建和基线差异。缺少目标证据时，巡检仍按[巡检的退出约定](inspection.md)提示复验。
