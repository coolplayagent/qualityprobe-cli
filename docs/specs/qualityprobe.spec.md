# Qualityprobe 功能设计

本文件是 qualityprobe-cli 验收自身实现时使用的设计基线。验收的起点是消费项目的一份 Markdown 设计，终点是能回指原文章节、具名用例和运行证据的报告。下表中的每个编号都对应独立的验收条目。

## 1 需求清单

例如，某个设计章节增加了一个新的已确认行为，原有清单少了这一行。`specs check` 应报告遗漏的编号，便于作者回到原文补齐清单。

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| SPEC-01 | design | 从标记的 Markdown 需求表提取编号、相对文档路径、完整章节、模块与功能描述，忽略代码示例。 |
| SPEC-02 | design | 以完整设计源核对清单，列出缺失、多余和字段不符的条目，包含未出现在清单中的文档。 |
| SPEC-03 | design | 对重复编号、缺少章节、标记后缺表和字段不全的权威需求返回输入错误。 |
| SPEC-04 | design | 跳过空 Wiki 标题并指出文件、行号与标题内容，沿用最近的有效章节。目录中没有需求表的文档不妨碍导出其他文档。 |
| SPEC-05 | skill | 随包的暂停沙箱示例分别编号 DB 更新失败时的返回码和 AG 终态。仅导入返回 204 的通过证据时，验收及回放均显示返回码 PASS、暂停状态 MISSING。 |
| SPEC-06 | skill | 开发缺表时用存量 spec 和本次修改补建需求表。随包导出修复示例仅有写入失败的通过证据时，原设计的空结果行为显示 MISSING、写入失败显示 PASS、仅从改动发现的行尾约定显示 PENDING。 |
| SPEC-07 | design | 从消费项目的原文逐行定位引用，核对需求编号、待定状态及每个编号的来源。摘录漂移、无效引用或缺少对应来源时报告错误。 |
| SPEC-08 | design | specs trace --write-lock 在校验引用后冻结完整规格导出、映射原始字节和所有登记来源全文的 SHA-256，包含待决与排除项的来源。拒绝覆盖，引用无效时不写出。 |
| SPEC-09 | design | specs trace --check-lock 重新校验引用及指纹。即使摘录仍在，登记全文或映射的字节变化、规格清单变化也返回 2，指出漂移材料并保留旧记录。 |
| SPEC-10 | design | specs export 的输出路径指向本次读入的任一设计原文时，返回 2 并保留原文。单文件和目录输入均受保护，目录中未声明需求的原文也受保护。同目录下的其他输出仍可正常写入。 |

## 2 测试执行

验收可以通过 Python 从真实接口调用产品，也可以导入另一个测试框架产出的具名结果。无论使用哪种方式，提供证据的一方都需要指明它验证了哪条规格。

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| RUN-01 | execution | 从带规格编号的 pytest 用例执行独立功能验收，记录实际用例结果与属性测试反例。 |
| RUN-02 | execution | 原生 JUnit 报告须与被测版本及完整收集数量相符，未知或待定规格的结果不能进入报告。 |
| RUN-03 | execution | 仅通过或失败的业务断言计入触达。直接或延迟加载 fixture 时，准备阶段的断言不计分，准备失败记为执行异常。 |
| RUN-04 | execution | 新验收默认在 pytest 和 JUnit 中拒绝一份用例结果绑定多个不同编号，指出用例并保留上次完整批次。显式 shared 模式和历史归档沿用原计分方式。 |
| RUN-05 | execution | 用一份冻结的测试检查两个不同的本地实现文件，只有目标规格旧版有业务断言失败且其余均有业务结论、新版相同具名用例全部通过，才报告区分成功。实验两侧均可独立复核。 |
| RUN-06 | execution | challenge 接受可重复的 --preserve 正式规格编号，同一份冻结测试在修复前后各运行一批，逐项报告保留规格的两侧状态。仅当修复项区分成功且每个保留项的相同具名用例在两版均全部通过时返回 0；对照未成立、保留项回归、缺测、用例不同或用例异常时返回 1。 |
| RUN-07 | execution | pytest 仅执行产品模块内部通过的断言时按缺少验收断言处理，同一用例在测试模块中另行比较产品结果时正常计分。 |
| RUN-08 | execution | pytest 仅有 assert True 等字面常量占位断言的成功调用不计入通过或触达，保留同一调用的其他有效断言。 |
| RUN-09 | execution | 异常组同时含用例断言失败和执行异常时保留两者，报告 FAIL 且已触达，标出未完成的证据。 |
| RUN-10 | execution | 产品模块抛出的内部 AssertionError 记为执行异常，不能给出业务失败结论或单独作为 challenge 区分实现的依据。 |
| RUN-11 | execution | challenge 对照中如断言失败同时伴有未完成的异常组证据，不能报告成功区分两个实现。 |
| RUN-12 | execution | 测试模块直接调用 pytest.fail，或其 pytest.raises、pytest.warns 的预期落空时，均记为业务断言失败，计入触达。产品模块内部调用相同辅助函数的失败仍记为执行异常。 |
| PLAN-01 | execution | cases export 校验归档后按正式编号、runner、类名及用例名去重导出四列 TSV，含失败、跳过、执行异常和缺席的必测绑定。无绑定或归档无效时返回 2，保留已有输出。 |
| PLAN-02 | execution | verify --case-plan 对每个缺席的必测绑定列出 absent，缺席本身不增触达，保留其他结果的触达。有业务失败为 FAIL，否则为 MISSING，完整批次返回 1。 |
| PLAN-03 | execution | 必测清单为空、表头或字段非法、含未知或待决编号、重复绑定时，启动测试前返回 2，保留上次完整索引。 |
| PLAN-04 | execution | Required bindings present 以全部必测绑定为分母，按已收到的必测绑定去重计数，跳过和执行异常均算收到。跨报告同一绑定的各次结果和额外用例仍正常计分。 |
| PLAN-05 | execution | 按正式编号、runner、原样类名和用例名匹配。pytest 类名留空，完整 node ID 含参数标识。改绑不能补缺，原生报告改名或分片重排不影响身份。 |
| GO-01 | execution | 随包配方将原生 Go 与 GoConvey 的具名用例或块及其结果与收集清单核对，生成可按规格和被测版本导入的 JUnit。 |
| NATIVE-01 | execution | 原生 JUnit 绑定、导入与复核以类名和用例名的二元组标识用例。两个不同身份即使拼接后同名，在报告中仍可区分。 |
| NATIVE-02 | execution | 清单与报告的具名用例不符、身份重复或输入已有验收回执时，绑定工具返回错误并保留上次生成的报告。 |
| NATIVE-03 | execution | 直接导入的 JUnit 用例带 result 属性且无结果子节点时，该值仅接受 completed、pass、passed、success、successful，忽略大小写。其他值返回 2，保留先前索引。无该属性或已有结果子节点时沿用原判定。 |
| JAVA-01 | execution | 随包配方按执行前清单绑定 Java JUnit 报告，导入与复核保留该构建的具名用例和结果。 |
| GTEST-01 | execution | 随包配方按执行前清单绑定 GoogleTest 报告，导入与复核保留各用例结果，禁用及运行时跳过均不计入覆盖。 |
| RUST-01 | execution | 随包配方按执行前清单绑定 Rust cargo-nextest 报告，导入与复核保留该构建的具名用例和结果。 |
| JEST-01 | execution | 随包配方按执行前清单绑定 Node.js Jest 报告，导入与复核保留该构建的具名用例和结果。 |

## 3 覆盖与证据

同一规格有一个通过的断言和一个被跳过的用例时，报告应计为已触达，并显示 `MISSING`。若本次导入的报告来自另一个构建，CLI 应报告输入错误，上一批完整证据仍可复核。

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| COV-01 | coverage | 重复和重排同一批证据时，覆盖数和逐项结论保持相同。 |
| COV-02 | coverage | 用全部已确认规格作分母，分别统计通过和触达。失败优先，跳过和缺失阻止通过，候选与待定项单列。同一 pytest 用例的子测试结果按同一口径归并。 |
| COV-03 | coverage | 兼容旧版 TSV 和 CRLF 文件，拒绝非法记录、重复编号和字段中的裸回车。 |
| COV-04 | coverage | verify、coverage 和 inspect 的 --problems-only 只省去 PASS 规格行及其明细，保留问题、待决、计数、基线变更、裁决与退出码，完整批次仍可回放。 |
| AUD-01 | audit | 离线复核校对规格快照、采集清单与原始证据，给出和现场相同的逐项结果。 |
| AUD-02 | audit | 巡检按预期构建和本次设计核对验收归档，标明错误版本或缺少复验的编号。 |
| AUD-03 | audit | 两版巡检列出已确认分母变化、删除、转待决和预期变化，显示对应的裁决依据或待核对。 |
| AUD-04 | audit | verify 将必测清单纳入归档校验和。coverage 和 inspect 可脱离外部清单还原缺席项及计分，损坏返回 2。未指定范围时兼容无清单的旧批次。 |
| AUD-05 | audit | 巡检额外指定的必测集合与批次不符或批次未带清单时，报告 CASE_PLAN_MISMATCH 并返回 1，列出待复验项，不报告目标覆盖率。顺序与换行差异不影响匹配。 |
| AUD-06 | audit | inspect --require-decisions 对原正式编号的移除、退回待决或预期改写核对裁决出处。缺少或仍为 NEEDS_REVIEW 时逐项提示并返回 1，证据匹配时保留实测计数。默认仅提示。 |
| AUD-07 | audit | inspect --require-decisions 按适用变更显示 Required decision references 实有数和应有数。移除用旧编号、退回待决用当前编号，无适用变更无需裁决文件并显示 0/0。 |
| AUD-08 | audit | coverage --design DESIGN --evidence EVIDENCE.tsv 只读复核显式索引对应的归档与设计，保留现场判定和退出码。标准错误打印所用快照与索引路径。无需顶层清单，不回退其他批次。缺设计、缺索引、归档无效、设计不符、传入自报证据或与 --artifacts、两个位置参数合用时返回 2。 |
| DIST-01 | skill | 发布包中的预编译 CLI 能在没有 Rust 和 Bazel 的独立消费项目运行 Python 验收。 |
| WORK-01 | workspace | 逐批保留证据和原始报告，执行或输入错误时保持上次完整证据可复核。 |
| WORK-02 | workspace | 消费项目中，skill 派生的设计、验收测试、规格清单、运行证据、缓存和缺陷实验统一归入项目根目录的 `.ai/qualityprobe/`。默认验收从该目录读取输入，旧位置的完整归档可只读复核。 |
| WORK-03 | workspace | 使用独立产物目录连续验收两个 FE，各自保留清单、证据索引、缓存和批次，可分别离线复核。报告与基线不符的诊断给出实际清单和证据路径。 |
| WORK-04 | workspace | verify 完整发布后（退出 0 或 1），标准错误单列 Run evidence 和相对于默认或指定产物目录的本批固定索引。相同设计和构建连续或并发验收仍可分别回放，标准输出格式不变。输入或采集失败不提供新批次路径。 |

## 4 设计与实现双向检视

设计要求退款金额达到 100 时拒绝。旧用例仅验证 99 和 101。实现却接受了 100，另有通知副作用。即使两项用例都通过，评审仍需核对边界冲突和未说明的通知。检视依据是独立盘点的实现行为及评审者给出的归属，不能替代业务断言。

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| IMPL-01 | inspection | inspect 同时指定 --implementation 和 --mapping 时，按当前正式编号去重统计已有实现依据的规格。未关联任何 aligned 或 conflict 行为的正式项逐条显示 MISSING_IMPLEMENTATION 并返回 1，待决项不进入分母。 |
| IMPL-02 | inspection | 逐项核对独立盘点中的行为。没有归属的行为显示 UNMAPPED_BEHAVIOR 并返回 1。明确 excluded 的行为列出排除理由，不抵扣任何规格的实现缺口。 |
| IMPL-03 | inspection | conflict 和 pending 分别显示 IMPLEMENTATION_CONFLICT 和 IMPLEMENTATION_PENDING，列明行为、目标编号、代码位置和观察结果并返回 1。同编号的其他符合项不能抵消冲突。 |
| IMPL-04 | inspection | 两表逐行原样匹配目标构建。行为重复、归属重复或未知、构建不符、处置与编号状态不符、字段或选项无效均返回 2，不输出巡检结论。 |
| IMPL-05 | inspection | 按 --code-root 或当前目录核实每项实现摘录（保留前后空白）及行号，含未归属和排除项。越界、文件缺失、引用漂移或路径逃逸返回 2，并定位问题记录。 |
| IMPL-06 | inspection | 实现检视与验收、裁决分别判定。保留匹配批次的实测计数和问题，不能用静态依据弥补未通过或不匹配的运行证据。--problems-only 仍保留实现缺口、冲突、待决及排除依据。 |
| IMPL-07 | skill | 安装包中的退款示例可复现 99 与 101 验收通过、100 的边界冲突以及未归属的通知行为。补测 100 后能观察到业务失败。 |

## 5 离线查询 CLI

<!-- qualityprobe:requirements -->

| 编号 | 模块 | 功能描述 |
|---|---|---|
| CLI-01 | runtime | 在空目录独立运行 `version`、`--version` 或 `-V`，均以退出码 0 仅输出相同的一行 `qualityprobe-cli X.Y.Z`，版本与发布包一致。`version --help` 和 `version -h` 打印该子命令用法，其他额外参数返回 2。 |
| CLI-02 | runtime | `capabilities` 默认列出当前 CLI 的能力，`--format json` 输出含整数 schema_version、cli_version、当前二进制平台和版本化能力 ID 的 JSON。查询可在没有项目、Python 或配置的空目录执行，目录保持为空。无效格式返回 2。 |

[必测范围与断言判定](../guardrails.md) · [如何运行这份基线的验收用例](../acceptance.md) · [逐项结果与计数规则](../coverage.md)
