# 韩梅梅 · GPUI 桌面版

本地测试构建，已在 Linux x86_64 的 KDE Wayland 和虚拟 X11 显示环境运行。主窗、设置、历史、生词本、划词工具条、截图编辑器和贴图使用 Rust GPUI。Python 负责数据、系统集成和服务调度，Node.js 运行混元推理。GPUI 启动路径无需 PyQt。源码仍保留原版入口，方便切回。

## 在 Linux 打开

1. 将压缩包解压到准备长期保留的位置。先从托盘退出原版，避免同时占用快捷键和 D-Bus 名称。
2. 在解压出的 hanmeimei-gpui 目录中运行 `./hanmeimei-gpui`。不要单独运行内部的 Rust 可执行文件。需要应用菜单入口时，在同一目录执行 `/usr/bin/python3 register-gpui.py`。它只注册当前目录，不替换旧版、不添加自启动。
3. 输入文本，按 Ctrl + Enter 翻译。右上角可以切换五套主题。托盘保留文本翻译、截图翻译、截图识别、划词助手、设置和退出。托盘驻留时，关闭主窗后可从托盘重新打开。
4. 「工具 → 连续滚动截图」会采集当前桌面的预览。框选可滚动的内容，避开固定栏。窗口收起后在原窗口缓慢滚动，每次保留大部分重叠。停约 3 秒自动完成，最长采集 45 秒。也可使用「拼接滚动截图」导入多张等大截图。

两版沿用原有的 manggo-replica 配置和历史数据库。首次使用前建议从原版备份。恢复备份会改变当前配置，确认后会先保存快照。退出 GPUI 后仍可运行原版。删除解压目录前，可移除用户应用目录中的 hanmeimei-gpui.desktop。

## 混元模型与 Chrome 共用

打开「设置 → 下载 / 校验共享模型」。桌面版读取韩梅梅 Chrome、Chromium 或 Edge 扩展注册的 local.duidu.chat 本地助手。如果已经在扩展中准备好模型，直接校验现有文件。也可以将环境变量 HANMEIMEI_HELPER 指向包含 hy/engine.mjs 的助手目录。

新机器请解压配套的本地助手，安装 Node.js 和 npm，在助手根目录运行 `node install.mjs` 注册浏览器，再在 hy 目录运行 `node setup.mjs` 安装 CPU 推理组件。下载模型需要联网，请保留该目录。只有桌面端需要时，可跳过浏览器注册并设置上述环境变量。

共用文件为 hy/Hy-MT2-1.8B-Q4_K_M.gguf，共 1,133,080,448 字节。桌面版调用扩展助手的下载、续传、文件锁和 SHA-256 校验逻辑。两端各有推理进程，桌面端空闲五分钟后释放。共用范围是韩梅梅扩展的混元模型，不包括 Chrome 内置翻译语言包。长文本自动分段，目标语言支持中英文。混元失败时不会切换到联网翻译。切换到已配置服务、云端 OCR、语音或同步时可能联网。

## 运行条件与验证范围

- Linux 使用系统 Python 3、PyGObject、Pillow、packaging、websockets、D-Bus、图形驱动和中文字体。KDE 快捷键与 Wayland 选区依赖桌面组件。截图使用 Spectacle，X11 选区使用 xsel。PDF 需要 pdftotext。OCR 需要已有 Paddle 环境或安装 Tesseract 与相应语言包。语音输入使用 PipeWire 的 pw-record，支持按住录音和再次按键停止。语音、条码、插件和离线服务仍需各自运行组件。插件隔离依赖 Linux 的 bubblewrap。
- 本地测试覆盖真实混元双向翻译、OCR、原图覆盖、图片编辑、托盘、主题、历史、生词、备份和服务配置。滚动拼接用可重复的模拟帧校验。未在个人云端账号、真实麦克风及所有多屏组合上验证。无法确认编辑目标时，替换操作会退回复制。划词工具条和部分高级设置与旧版的交互有差异。
- Windows 和 macOS 提供源码适配与构建工作流，尚未通过对应系统的实机验收。安装 desktop/requirements.txt 所列依赖后用 hanmeimei.cmd 或 hanmeimei.command 启动。截图、辅助功能和输入监听需要系统授权。两端默认使用系统朗读，OCR 需安装可在 PATH 找到的 Tesseract 及中英文语言包。旧版 KDE 专用操作与 Linux 插件沙箱仅在 Linux 支持。

## 从源码构建和检查

安装 Rust、GPUI 系统开发库和 Wayland 编译依赖，具体列表见 .github/workflows/gpui.yml。在 Linux 仓库根目录执行以下命令。

```sh
sh native/build.sh
cargo build --locked --manifest-path desktop/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml
/usr/bin/python3 tests/native_host.py
/usr/bin/python3 tests/native_scroll.py
/usr/bin/python3 tests/native_voice.py
tmp=$(mktemp -d)
XDG_CONFIG_HOME="$tmp" XDG_DATA_HOME="$tmp" dbus-run-session -- /usr/bin/python3 tests/native_tray.py
./hanmeimei-gpui
```

本机配置好离线翻译、OCR 和扩展模型后，可给 native_host.py 加上 --local --hy 做实测。打包命令为 `sh packaging/gpui-local.sh dist/hanmeimei-linux.tar.gz`。源码包不含个人配置、推理依赖或模型权重。
