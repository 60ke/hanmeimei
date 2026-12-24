韩梅梅桌面版支持文本翻译、划词、截图识别和生词本。混元本地翻译支持逐段显示，可复用 Chrome 本地助手的模型。模型和助手需单独安装。

新配置默认使用微软翻译，也可选择 Google、混元本地或自定义服务。微软和 Google 会接收待翻译文本，代理可在「设置 → 网络代理」中调整。主题预览已移入设置，语音输入位于原文框。

| 平台 | 下载文件 | 启动方式 |
| --- | --- | --- |
| Windows x64 | `hanmeimei-windows-x64.zip` | 完整解压，运行 `hanmeimei.cmd` |
| macOS Apple 芯片 | `hanmeimei-macos-arm64.tar.gz` | 解压后运行 `hanmeimei.command` |
| macOS Intel | `hanmeimei-macos-x64.tar.gz` | 解压后运行 `hanmeimei.command` |
| Ubuntu / Debian | `hanmeimei-linux-amd64.deb` | `sudo apt install ./hanmeimei-linux-amd64.deb` |
| Fedora | `hanmeimei-linux-x86_64.rpm` | `sudo dnf install ./hanmeimei-linux-x86_64.rpm` |
| Linux 单文件 | `hanmeimei-x86_64.AppImage` | `chmod +x hanmeimei-x86_64.AppImage && ./hanmeimei-x86_64.AppImage` |
| Linux 便携目录 | `hanmeimei-linux-x86_64.tar.gz` | 解压后运行 `./hanmeimei-gpui` |

Linux 需要 x86_64、glibc 2.39+、Vulkan 驱动及 XKB 库。请先退出旧版，避免快捷键冲突。安装包未做开发者签名或 Apple 公证，可用 `SHA256SUMS` 校验。

[安装与使用说明](https://github.com/60ke/hanmeimei/blob/main/desktop/README.md) · [旧版 Qt 下载](https://github.com/60ke/hanmeimei/releases/tag/v0.1.1)
