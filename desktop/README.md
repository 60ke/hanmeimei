# 韩梅梅桌面版 · Rust 迁移预览

主窗、设置、固定单词栏与截图浮窗沿用 GPUI。程序直接启动原生后端，无需安装 Python、Node.js 或 Chrome 助手。历史、生词与部分设置沿用 manggo-replica 用户目录。预览版尚未与旧版全部功能对齐，首次试用请先备份原资料，避免同时运行两个版本。

## 启动

- Linux 便携包解压后运行 `./hanmeimei-gpui`，也可使用 DEB、RPM 或 AppImage。AppImage 无 FUSE 时可追加 `--appimage-extract-and-run`。
- Windows 包解压后运行 `hanmeimei.exe`。macOS 包解压后运行 `hanmeimei.command`。这两个平台需要另行验证。
- Linux 需要 Vulkan、XKB、字体与图形桌面。选区截图需 Spectacle 或 gnome-screenshot，文字识别复用已安装的 PaddleOCR 模型，未安装时默认使用 Tesseract 及语言包。录音和播放使用 FFmpeg，千问语音识别使用随包的 Rust 推理程序，Whisper 模型使用 whisper-cli。PDF 文本提取使用 pdftotext。Linux 插件由 Bubblewrap 隔离，划词助手需要 wl-paste 或 xclip。依赖按功能调用。

## 使用

新配置使用微软翻译。Ctrl + Enter 翻译，三击输入框全选。单词栏默认收起，双击英文单词展开，点击美式或英式喇叭朗读。截图翻译会在独立浮窗显示。在线服务会收到原文，Edge 朗读会发送朗读文字。代理在设置中调整。

混元可在「本地模型」下载和校验。程序直接查找浏览器注册的 local.duidu.chat 助手目录，复用 hy/Hy-MT2-1.8B-Q4_K_M.gguf。也可用 HANMEIMEI_HELPER 指定共享目录。未发现共享目录时使用用户数据目录。通过 Rust 绑定在进程内调用 llama.cpp，原有本地中英模型通过 CTranslate2 与 SentencePiece 读取。

## 构建与验证

使用 Rust 2024 工具链、CMake、Clang/libclang、C++ 编译器和平台开发库。依赖安装与构建命令见 [CI](../.github/workflows/gpui.yml)。

```sh
cargo build --locked --release --manifest-path desktop/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml
desktop/target/release/hanmeimei-desktop --self-test
bash packaging/native-archive.sh dist/hanmeimei-Linux-X64.tar.gz desktop/target/release/hanmeimei-desktop
```

旧 Qt 代码和旧版宿主仅用于兼容性对照。原生打包按白名单只收录可执行文件、图标、说明及许可。第三方插件可携带脚本，宿主通过内嵌 QuickJS 运行支持的 ES 模块，不提供 Node.js 环境。当前支持范围不包含所有旧版插件 API、Bob/Pot 适配器、完整云厂商专用协议及旋转文字的完整透视校正。恢复支持历史、生词、术语和部分外观设置，服务账户和密钥请留在本机。
