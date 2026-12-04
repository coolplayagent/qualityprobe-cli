# qualityprobe-cli 第二大脑

## About me

我是软件工程师，希望在开发阶段发现并减少功能性问题。

## Current projects

今年开发 qualityprobe-cli。skill 引导 LLM 选择测试方法、编写可执行断言，Rust CLI 汇总功能规格的验收证据。用 Bazel 定义和构建模块，模块内采用 DDD。skill 可按需要定义多个 agent 看护不同能力。

Agent 在设计阶段、开发阶段和质量巡检中都必须使用 [qualityprobe-cli skill](skills/qualityprobe-cli/SKILL.md)。设计时确定可验收行为、反例及待裁决项。开发时按已确认编号执行断言，交付逐项结果和证据路径。质量巡检时按版本复核验收覆盖率、触达率和未通过的规格。消费项目中本 skill 生成的文件统一放在项目根目录的 `.ai/qualityprobe/`。

## How to talk to me

默认用中文。先给结论和下一步，再简述依据。需要我做决定时一次只问一个问题，等待回答。

## How this folder works

- `raw/` 保存原始来源，放入后永不编辑。补充材料另建文件。
- `wiki/` 保存从来源整理出的知识页，写作时维护相关页之间的链接。
- `docs/` 保存开发者使用的功能规格、架构设计与验收约定。
- `skills/qualityprobe-cli/` 是发布源目录，入口为 `SKILL.md`。
- 发布逻辑必须定义在仓库的 `.github/workflows/release.yml`。由 GitHub Actions 构建并验收 Linux 和 Windows 的 x86_64、ARM64 二进制，将四个平台打入同一 skill 包，上传 GitHub Release 和验收材料，再部署同版本的 GitHub Pages。解压后的目录名为 `qualityprobe-cli`。

## Wiki rules

一页一个想法。用 `[[页面名]]` 互链。`wiki/index.md` 用一行链接和简介登记每个页面。增删页面或改名时同步更新索引与引用。
