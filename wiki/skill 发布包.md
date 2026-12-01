# skill 发布包

成品是可解压安装的 qualityprobe-cli skill。以 skills/qualityprobe-cli/ 为发布来源，用 Bazel 将入口、示例、CLI 与许可证组装为单一顶层目录。交付前从仓库外的临时目录运行示例，检查实际报告。

包内 skill 可以独立提供测试设计或证据复核指引。[[项目目标]] 说明优先级，[[模块架构]] 说明 CLI 的组成。
