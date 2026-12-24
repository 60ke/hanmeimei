#!/usr/bin/env bash
# Debian / Ubuntu x86_64. Run as the development user.
set -euo pipefail
cd "$(dirname "$0")/../desktop"
[[ $(uname -sm) == "Linux x86_64" ]] || { echo "Linux x86_64 required" >&2; exit 1; }
as_root=()
if (( EUID != 0 )); then as_root=(sudo -n); fi
"${as_root[@]}" apt-get update
DEBIAN_FRONTEND=noninteractive "${as_root[@]}" apt-get install -y --no-remove \
  build-essential git pkg-config cmake clang libclang-dev libssl-dev libasound2-dev \
  libxkbcommon-x11-dev libxkbcommon-dev libfontconfig1-dev libwayland-dev libwayland-bin \
  libxcb1-dev libx11-dev libvulkan1 mesa-vulkan-drivers fonts-noto-cjk dbus-x11 \
  xvfb xdotool x11-utils xkb-data ca-certificates curl bzip2
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null; then
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
fi
rustup toolchain install stable --profile minimal --component rustfmt
cargo +stable fetch --locked --target x86_64-unknown-linux-gnu
cache="${SHERPA_ONNX_ARCHIVE_DIR:-$HOME/.cache/hanmeimei/sherpa}"
mkdir -p "$cache"
file=sherpa-onnx-v2.0.4-linux-x64-static-lib.tar.bz2
digest=26b2dcc7d07885bf3d0662c656bd6f8bdd24f83dad024fead68b1571aba052ed
if ! echo "$digest  $cache/$file" | sha256sum --check --status; then
  tmp=$(mktemp "$cache/download.XXXXXX")
  trap 'rm -f "$tmp"' EXIT
  curl -fSL --retry 3 "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/$file" -o "$tmp"
  echo "$digest  $tmp" | sha256sum --check
  mv "$tmp" "$cache/$file"
fi
