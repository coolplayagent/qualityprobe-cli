# skill 发布包

GitHub Actions 从版本标签构建并验收 qualityprobe-cli，将可安装的 skill 包和证据上传至 GitHub Releases，并部署同版本的 Pages 下载页。归档只有一个顶层目录，包含入口、`agents/` 下的设计 spec 定位、约束审查和功能验收 agent、测试设计指引、许可证和 `assets/` 下四个原生 CLI，分别面向 Linux 与 Windows 的 x86_64、ARM64。

消费项目的派生设计、规格清单、测试与验收证据统一写入该项目的 `.ai/qualityprobe/`。[[项目目标]] 说明交付目的，[[模块架构]] 说明 CLI 组成。[发布工作流](../.github/workflows/release.yml)
