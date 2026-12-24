# 韩梅梅桌面版

- 先读 [项目交接](docs/PROJECT_CONTEXT.md)，按任务查阅其中链接。用中文汇报影响用户的改动和实际验证结果。
- 默认修改 desktop 下的 Rust + GPUI 实现。根目录的 Python、旧 JS 和 Qt 界面用于查证历史行为，保持原生安装包独立于 Python、Node.js。
- 界面改动先看 [设计决策和截图](docs/DESIGN.md)。复用共享组件，同时检查普通和窄窗口，以及其他共用该组件的菜单。
- 在仓库根运行 bash scripts/codex-verify.sh。Linux 窗口改动再加 --gui，并实际验证受影响的操作。云端依赖见 [开发指南](docs/DEVELOPMENT.md)。
- 不提交账号、密钥、用户数据库、真实剪贴板内容、模型或私人桌面截图。发布标签会触发正式发版，日常验证使用普通分支。
