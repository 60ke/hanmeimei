# 桌面程序如何工作

下表路径相对 [desktop/src](../desktop/src)。从界面事件往下追踪，先确认用户触发的动作，再看后台返回的状态和最终渲染。

| 入口 | 职责 |
| --- | --- |
| main.rs、editor.rs | GPUI 窗口、输入、语言方向、翻译动作与分段结果 |
| panels.rs、preferences.rs、icons.rs | 面板、设置控件和图标。配套文案见 desktop/assets，主题见 desktop/themes.json |
| words.rs、selection.rs、popup.rs | 停靠查词、划词和浮窗 |
| backend/mod.rs、settings.rs | 后台请求分发、状态与设置持久化。耗时工作通过事件返回界面 |
| backend/translate.rs、model.rs | 翻译服务、分段、缓存和取消，混元经 llama.cpp 本地执行 |
| backend/media.rs、picture.rs、helpers.rs | 截图、图像处理、识别、音频和资源准备 |
| bin/hanmeimei-inference.rs | 独立推理进程，用 sherpa-onnx 和 ONNX Runtime 处理识别，隔离原生库冲突 |
| backend/store.rs、sync.rs、transfer.rs、remote.rs | SQLite 数据、词典、远端服务、同步和导入导出 |
| backend/linux.rs、plugin.rs | Linux 托盘、系统集成与插件执行 |

## 两条容易误判的路径

1. 截图成功后还要拿到识别文本，交给翻译服务，再把结果送回浮窗。分别检查取消、空文本、缺少识别模型和网络失败。安装包需同时包含两个可执行文件。
2. 混元共享的是文件。设置 HANMEIMEI_HELPER 时使用其 hy 子目录，否则查找浏览器的 local.duidu.chat 原生消息主机清单和本地存储。目标为 Hy-MT2-1.8B-Q4_K_M.gguf，大小 1,133,080,448 字节。以 [model.rs](../desktop/src/backend/model.rs) 的 SHA-256 为准。Chrome 内置翻译语言包不能当作 GGUF 使用。
