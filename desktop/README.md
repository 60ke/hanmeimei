# 韩梅梅桌面版

已在 Linux x86_64 的 KDE Wayland 和虚拟 X11 显示环境运行。主窗、设置、历史、生词本、划词工具条、截图编辑器和贴图使用 Rust GPUI。Python 负责数据、系统集成和服务调度，Node.js 运行混元推理。GPUI 启动路径无需 PyQt。源码仍保留原版入口，方便切回。

## 下载与启动

从 [GitHub Releases](https://github.com/60ke/hanmeimei/releases/latest) 下载对应平台的文件。校验值见同一版本的 `SHA256SUMS`。

如需测试开发版，可在 [GitHub Actions](https://github.com/60ke/hanmeimei/actions/workflows/gpui.yml) 中打开一次成功的构建，下载对应平台的 Artifacts。先解压 GitHub 的外层 ZIP，再选择对应的安装包。每个压缩包旁都带有 SHA-256 校验文件。使用便携压缩包时请保留整个解压目录。

| 平台 | 产物 | 启动入口 |
| --- | --- | --- |
| Ubuntu 24.04+ / Debian 13+ x86_64 | .deb | sudo apt install ./hanmeimei-gpui_*.deb |
| Fedora x86_64 | .rpm | sudo dnf install ./hanmeimei-gpui-*.rpm |
| Linux x86_64 单文件 | .AppImage | chmod +x ./hanmeimei-gpui-*.AppImage |
| Linux x86_64 便携目录 | hanmeimei-Linux-X64.tar.gz | ./hanmeimei-gpui |
| Windows x64 | hanmeimei-Windows-X64.zip | hanmeimei.cmd |
| macOS Intel | hanmeimei-macOS-X64.tar.gz | hanmeimei.command |
| macOS Apple 芯片 | hanmeimei-macOS-ARM64.tar.gz | hanmeimei.command |

Windows 和 macOS 的 CI 包含 Python 3.12 与桌面依赖。Linux 的 DEB、RPM 和目录版使用系统 Python 和 GI。可选的模型、第三方程序和本地助手需单独准备。这些构建没有开发者证书签名或 Apple 公证。安装前请核对来源和校验值。

## 在 Linux 打开

Linux 需要 glibc 2.39 或更高版本、Vulkan 驱动和 XKB 桌面库。先从托盘退出旧版，避免同时占用快捷键和 D-Bus 名称。三种新格式共用用户配置，任选一种即可。混元模型和 Chrome 本地助手不随包分发。

- DEB / RPM 安装后从应用菜单打开「韩梅梅」，或执行 `hanmeimei-gpui`。包名与旧版不同，可以共存。卸载用 `sudo apt remove hanmeimei-gpui` 或 `sudo dnf remove hanmeimei-gpui`。
- AppImage 加上执行权限后，执行 `./hanmeimei-gpui-*.AppImage`。没有 FUSE 时追加 `--appimage-extract-and-run`。优先使用系统 Python 和 GI，在依赖不全时自动使用内置 Python。内置环境不含 GI，此时托盘和全局快捷键可能受限。
- 标签构建的安装包使用标签版本。开发版使用 Cargo 版本加工作流运行编号。解压外层 ZIP 后，可在产物目录执行 `sha256sum -c *.sha256`。

1. 使用 tar.gz 便携版时，将压缩包解压到准备长期保留的位置。
2. 在解压出的 hanmeimei-gpui 目录中运行 `./hanmeimei-gpui`。不要单独运行内部的 Rust 可执行文件。需要应用菜单入口时，在同一目录执行 `/usr/bin/python3 register-gpui.py`。它只注册当前目录，不替换旧版、不添加自启动。
3. 输入文本，按 Ctrl + Enter 翻译。在设置中点击缩略图切换五套主题。托盘保留文本翻译、截图翻译、截图识别、划词助手、设置和退出。托盘驻留时，关闭主窗后可从托盘重新打开。
4. 原文框的麦克风按钮用于开始和停止语音输入。截图翻译会先框选、识别，再用当前服务翻译。Linux 需要 Spectacle 或 gnome-screenshot。未配置 PaddleOCR 时可使用系统 Tesseract 和所需的语言包。

## 翻译服务与网络

新配置默认使用微软翻译。主界面右侧的服务菜单和「设置 → 默认翻译服务」均可切换到 Google 翻译、混元本地或自定义服务，切换后自动保存。微软和 Google 使用免密在线接口，服务商可能限流或调整可用性。原文（包括截图识别出的文字）会发送至所选服务。敏感内容请先切换到混元本地。

在「设置 → 网络代理」选择跟随系统、直接连接或手动代理。填写 HTTP 或 HTTPS 代理地址后点击「手动代理」启用。微软与 Google 共用此设置。手动代理连接失败时不会自动换服务。

两版沿用原有的 manggo-replica 配置和历史数据库。首次使用前建议从原版备份。恢复备份会改变当前配置，确认后会先保存快照。退出 GPUI 后仍可运行原版。删除解压目录前，可移除用户应用目录中的 hanmeimei-gpui.desktop。

## 从旧版切换

在「设置」中调整窗口位置、托盘单击操作、服务顺序、语言组合快捷键、字体、强调色、划词工具栏、截图工具栏和图片导出。按键模式默认 Ctrl + Enter，可切换到 Enter 翻译。编辑服务时，测试连接会发送固定样例到填写的地址，不会保存表单。更换地址需要重新填写密钥。

选择「仅图标」「仅文字」或「图标与文字」后，下次划词会使用新样式。部分应用不提供选区或可编辑目标。macOS 和 Windows 通过系统复制快捷键读取选区，会改变剪贴板内容。不能安全替换时会保留译文供手动粘贴。KDE 的窗口位置遵循显示器可用区域。

## 混元模型与 Chrome 共用

打开「设置 → 下载 / 校验共享模型」。桌面版读取韩梅梅 Chrome、Chromium 或 Edge 扩展注册的 local.duidu.chat 本地助手。如果已经在扩展中准备好模型，直接校验现有文件。也可以将环境变量 HANMEIMEI_HELPER 指向包含 hy/engine.mjs 的助手目录。

新机器请解压配套的本地助手，安装 Node.js 和 npm，在助手根目录运行 `node install.mjs` 注册浏览器，再在 hy 目录运行 `node setup.mjs` 安装 CPU 推理组件。下载模型需要联网，请保留该目录。只有桌面端需要时，可跳过浏览器注册并设置上述环境变量。

共用文件为 hy/Hy-MT2-1.8B-Q4_K_M.gguf，共 1,133,080,448 字节。桌面版调用扩展助手的下载、续传、文件锁和 SHA-256 校验逻辑。两端各有推理进程，桌面端空闲五分钟后释放。共用范围是韩梅梅扩展的混元模型，不包括 Chrome 内置翻译语言包。长文本自动分段，目标语言支持中英文。混元失败时不会切换到联网翻译。切换到已配置服务、云端 OCR、语音或同步时可能联网。

## 运行条件与验证范围

- Linux 使用系统 Python 3、PyGObject、Pillow、packaging、websockets、D-Bus、图形驱动和中文字体。KDE 快捷键与 Wayland 选区依赖桌面组件。截图使用 Spectacle，X11 选区使用 xsel。PDF 需要 pdftotext。OCR 需要已有 Paddle 环境或安装 Tesseract 与相应语言包。语音输入使用 PipeWire 的 pw-record，支持按住录音和再次按键停止。语音、条码、插件和离线服务仍需各自运行组件。插件隔离依赖 Linux 的 bubblewrap。
- 本地测试覆盖真实混元双向翻译、OCR、原图覆盖、图片编辑、托盘、主题、历史、生词、备份和服务配置。滚动拼接用可重复的模拟帧校验。未在个人云端账号、真实麦克风及所有多屏组合上验证。无法确认编辑目标时，替换操作会退回复制。划词工具条和部分设置与旧版的交互有差异。
- Windows 和 macOS 还需要交互式桌面验收。直接运行源码时先安装 desktop/requirements.txt 所列依赖。截图、辅助功能和输入监听需要系统授权。两端默认使用系统朗读，OCR 需安装可在 PATH 找到的 Tesseract 及中英文语言包。旧版 KDE 专用操作与 Linux 插件沙箱仅在 Linux 支持。

## 持续集成

主分支推送、GPUI 功能分支推送、面向主分支的合并请求、v 开头的标签和手动触发都会运行 GPUI 工作流。各平台使用 Cargo.lock 构建 release 版本。Linux、Windows 和 macOS Intel 会运行 Rust 测试、解压包、再次运行服务与迁移测试，并启动可执行文件自检。Apple 芯片版在 Intel Mac 上交叉编译，使用 ARM64 Python 与专用依赖，检查二进制架构。服务测试运行在构建机上，不能代替 Apple 芯片的图形界面实测。工作流上传构建产物，旧版 Qt 工作流仅构建测试包。

推送 `v主版本.次版本.修订号` 标签（例如 `v0.2.0`）会在全部平台通过后自动发布 GitHub Release。工作流检查七个安装包的 SHA-256，统一文件名并生成 `SHA256SUMS`。推荐页使用 `releases/latest/download/` 下的固定文件名。

## 从源码构建和检查

安装 Rust、GPUI 系统开发库和 Wayland 编译依赖，具体列表见 .github/workflows/gpui.yml。在 Linux 仓库根目录执行以下命令。

```sh
sh native/build.sh
cargo build --locked --manifest-path desktop/Cargo.toml
cargo test --locked --manifest-path desktop/Cargo.toml
/usr/bin/python3 tests/native_host.py
/usr/bin/python3 tests/native_migration.py
/usr/bin/python3 tests/native_scroll.py
/usr/bin/python3 tests/native_voice.py
tmp=$(mktemp -d)
XDG_CONFIG_HOME="$tmp" XDG_DATA_HOME="$tmp" dbus-run-session -- /usr/bin/python3 tests/native_tray.py
./hanmeimei-gpui
```

本机配置好离线翻译、OCR 和扩展模型后，可给 native_host.py 加上 --local --hy 做实测。打包命令为 `sh packaging/gpui-local.sh dist/hanmeimei-linux.tar.gz`。源码包不含个人配置、推理依赖或模型权重。
