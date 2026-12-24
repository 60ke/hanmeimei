# Codex 云端与 Linux 开发

选择 60ke/hanmeimei 的 main 分支。从仓库根运行。新环境使用 Debian 或 Ubuntu x86_64，需要可安装软件包的权限。依赖已准备好的环境可跳过安装。

## 初始化

```bash
bash scripts/codex-setup.sh
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTUP_TOOLCHAIN=stable
```

[初始化脚本](../scripts/codex-setup.sh)安装编译器、Clang、CMake、X11、Wayland、音频与字体依赖，以及 Xvfb 和 Mesa。它按 Cargo.lock 预取当前平台依赖，并按上游发布的 SHA-256 校验 sherpa-onnx 2.0.4 静态库。需要访问系统包源、Rust 工具链、crates.io 和 GitHub Releases。无需翻译密钥或用户模型。已有受管工具链时可复用平台提供的等价依赖。

## 每次验证

```bash
bash scripts/codex-verify.sh --gui
```

[验证脚本](../scripts/codex-verify.sh)在 desktop 目录执行 cargo fmt --check、cargo build --locked、cargo test --locked，再为两个程序分别执行空 PATH 自检。加 --gui 时在独立 D-Bus 和 Xvfb 中按窗口类及中文标题检查启动。检查窗口出现后退出，不会自动点击或验证截图翻译。只检查后端时省略 --gui。

首次构建会编译 C++ 依赖。默认并行度为 2，内存不足时设置 CARGO_BUILD_JOBS=1 和 CMAKE_BUILD_PARALLEL_LEVEL=1。找不到 libclang 时检查 libclang-dev 和 LIBCLANG_PATH。下载失败时可将已校验的静态库压缩包放到 SHERPA_ONNX_ARCHIVE_DIR 指向的目录。保留 Cargo 缓存，避免反复清理 target。

## 调试与发布

有图形桌面时在 desktop 下执行 cargo run --locked --bin hanmeimei-desktop。先按 [设计](DESIGN.md) 对照界面，再按 [验收顺序](ROADMAP.md) 选取相关场景。提交截图前检查用户名、文件路径和真实数据。

[GitHub Actions](../.github/workflows/gpui.yml) 负责 Linux x64、Windows x64、macOS Intel 和 ARM64 构建。Linux 提供 tar.gz、deb、rpm、AppImage。推送 main 用于验证，正式发布使用 vMAJOR.MINOR.PATCH 标签。云端环境保存、GitHub Actions 和 GitHub Releases 互相独立。
