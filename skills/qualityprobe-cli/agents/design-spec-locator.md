---
name: design-spec-locator
description: 在消费项目中只读查找主 agent 指定功能的设计 spec，返回后续分析可直接打开的文档位置。项目内没有设计时，用云捷设计桌面读取该功能的设计文档。只定位，不修改任何文档。
---

# 定位功能的设计 spec

从给定的项目根目录和功能指引开始。只读检索，以设计原文为依据，把定位结果放在本次回复中。

## 项目内文档

1. 在项目根目录和各子模块中寻找 `codespec/`、`openspec/`、`specs/` 等规格目录，递归查看其中的文档。普通 Markdown 设计稿也是候选，即使尚无需求表。
2. 按功能指引中的编号、名称或行为查找，打开候选文档，核对章节和正文。线索不足时，沿项目文档索引、相互引用和正文中发现的业务术语继续查找。核实文档用途，区分正式设计、提案和测试夹具，避免把示例当作功能定义。

## 云捷设计桌面

云捷（CloudDevOps）上管理的服务，Feature 设计通常不在代码仓里，而在 FE 的设计桌面。项目内查不到，或功能指引直接给出 FE 编号时，用 clouddevops-cli skill 的 `cdo` 读取；命令与二进制路径以该 skill 为准。未登录或二进制不可用时报告阻塞，不要改用抓网页的方式绕过。

1. 定位 FE。指引给出 `FE` 编号时直接使用。只给名称或行为描述时，先用 `cdo domain search "<关键字>"` 确认空间——同名空间很常见，同名时改用 domainId——再在空间内按标题搜索：

   ```sh
   cdo workitem list -D "<空间名或 domainId>" --category feature --title "<功能名>" --per-page 10 --json=result.number,result.title,result.status
   ```

   多个候选时，用标题、状态和详情正文核对，不要只按名字挑一个。

2. 读设计文档。先查询 Wiki 编号与章节清单，再取全文：

   ```sh
   cdo design view <FE> --json=编号,标题,Wiki编号,段落数.documentName
   ```

   `段落数` 不是数字，而是段落列表，`documentName` 是章节名。用章节清单对照下一步导出的全文。FE 未关联设计时返回的是一组全为 `null` 的关联字段（用 `--json` 过滤后是 `{}`）：`Wiki编号` 为空就说明没有设计文档，此时不要继续猜。

3. 准备可直接打开的副本并核对正文。在消费项目根目录执行，用上一步的 Wiki 编号把 Markdown 导出到该项目的 `.ai/qualityprobe/`：

   ```sh
   artifacts=".ai/qualityprobe/$fe"
   mkdir -p "$artifacts"
   cdo wiki save "$wikiSn" --output "$artifacts/wiki.md"
   ```

   导出文件为 UTF-8 Markdown，保留长表格和正文，逐章打开，连同表格、子节和测试建议通读。需要看平台原始结构时，`cdo design view <FE>` 返回每个段落的 `content` HTML。

   `cdo design fetch <FE> -o <目录>` 也能导出 Markdown，但它会一并获取所属服务的设计模板；没有该服务模板权限时整条命令以 `PERMISSION_DENIED` 失败且不落文件，这不代表没有设计正文。遇到这种情况改用 `wiki save`。

为全部九章填写[章节覆盖表](../references/fe-wiki-review.md)，逐章附上判定所依据的子节或原句。第 2.3 节即使已有接口清单，也要检查场景、设计约束、故障处理、安全、性能、可服务性及测试建议。拿不到正文或某章缺页时，交代具体缺件。

云捷侧只读：不执行 `design create`、`design edit`、`design sync`、`design update-section`、`design add-tag`，不新建或修改 Wiki。导出的副本只写到消费项目的 `.ai/qualityprobe/`，不回写项目仓库。

## 输出

对每份命中的设计文档，返回位置、原文章节标题和一句匹配依据。项目内文档给项目相对路径；云捷文档交付 FE 编号、Wiki 编号、可复读的整份正文位置和完整章节覆盖表。下游依此逐章提取并回填规格编号。

同一功能由多份文档共同定义时，逐份说明各自规定的行为。若同名候选指向不同功能且现有指引不足以区分，列出候选位置及区分点，供进一步确认。查无匹配时，列出实际查过的目录、关键词，以及查过的 FE 编号和空间。
