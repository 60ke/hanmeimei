#!/usr/bin/env bash
# Normalize the tested CI archives to permanent /releases/latest/download URLs.
set -euo pipefail
cd "$1"
sha256sum --check --strict ./*.sha256
mkdir release
stage() {
  [[ $# == 2 && -s "$2" && -f "$2.sha256" ]]
  cp "$2" "release/hanmeimei-$1"
}
stage linux-amd64.deb hanmeimei-gpui_*_amd64.deb
stage linux-x86_64.rpm hanmeimei-gpui-*.x86_64.rpm
stage x86_64.AppImage hanmeimei-gpui-*-x86_64.AppImage
stage linux-x86_64.tar.gz hanmeimei-Linux-X64.tar.gz
stage windows-x64.zip hanmeimei-Windows-X64.zip
stage macos-x64.tar.gz hanmeimei-macOS-X64.tar.gz
stage macos-arm64.tar.gz hanmeimei-macOS-ARM64.tar.gz
(cd release && sha256sum hanmeimei-* > SHA256SUMS && sha256sum -c SHA256SUMS)
