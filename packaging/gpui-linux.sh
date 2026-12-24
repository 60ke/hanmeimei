#!/usr/bin/env bash
# Stage all three x86_64 packages from the same tested GPUI distribution.
set -euo pipefail
src=$(realpath "$1")
mkdir -p "$2"
out=$(realpath "$2")
version=$3
runtime=$(realpath "$4")
python=$(realpath "$5")
[[ "$version" =~ ^[0-9]+(\.[0-9]+)+$ && $(uname -m) == x86_64 ]]
test -x "$src/desktop/hanmeimei-desktop"
test -x "$python/bin/python3"
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $runtime" | sha256sum -c -
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
root="$tmp/root"
id=hanmeimei-gpui
prefix="$id-$version"
mkdir -p "$root/usr/"{lib,bin,share/applications,share/icons/hicolor/512x512/apps}
cp -a "$src" "$root/usr/lib/$id"
find "$root/usr/lib/$id" -name __pycache__ -type d -prune -exec rm -rf {} +
cat >"$root/usr/bin/$id" <<'LAUNCH'
#!/bin/sh
exec /usr/lib/hanmeimei-gpui/hanmeimei-gpui "$@"
LAUNCH
chmod 755 "$root/usr/bin/$id"
cat >"$root/usr/share/applications/$id.desktop" <<'ENTRY'
[Desktop Entry]
Type=Application
Name=韩梅梅
Name[zh_CN]=韩梅梅
Comment=Translate text and screenshots
Comment[zh_CN]=文本翻译、划词与截图识别
Exec=hanmeimei-gpui
Icon=hanmeimei-gpui
StartupWMClass=hanmeimei-gpui
Terminal=false
Categories=Utility;
ENTRY
install -m644 "$src/assets/hanmeimei/theme-icon.png" "$root/usr/share/icons/hicolor/512x512/apps/$id.png"
mkdir "$root/DEBIAN"
cat >"$root/DEBIAN/control" <<CONTROL
Package: $id
Version: $version
Architecture: amd64
Maintainer: 60ke <10956315+60ke@users.noreply.github.com>
Section: utils
Priority: optional
Depends: libc6 (>= 2.39), libgcc-s1, libstdc++6, libxcb1, libwayland-client0, libxkbcommon0, libxkbcommon-x11-0, libvulkan1, libfontconfig1, python3 (>= 3.10), python3-gi, python3-pil, python3-packaging, python3-websockets, tesseract-ocr, tesseract-ocr-eng, tesseract-ocr-chi-sim
Recommends: wl-clipboard, xclip, gir1.2-atspi-2.0, kde-spectacle | gnome-screenshot
Description: Hanmeimei desktop translator and screenshot tools
CONTROL
deb="$out/${id}_${version}_amd64.deb"
dpkg-deb -Zxz --root-owner-group --build "$root" "$deb"
rm -r "$root/DEBIAN"

cat >"$tmp/desktop.spec" <<'SPEC'
Name: hanmeimei-gpui
Version: %{pkgver}
Release: 1
Summary: Hanmeimei desktop translator and screenshot tools
License: GPL-3.0-only
URL: https://github.com/60ke/hanmeimei
BuildArch: x86_64
AutoReqProv: no
Requires: glibc >= 2.39, libgcc, libstdc++, libxcb, wayland-libs, libxkbcommon, libxkbcommon-x11, vulkan-loader, fontconfig
Requires: python3 >= 3.10, python3-gobject-base, python3-pillow, python3-packaging, python3-websockets, tesseract, tesseract-langpack-eng, tesseract-langpack-chi_sim
%description
Translate text and screenshots with Hanmeimei's GPUI desktop application.
%install
mkdir -p "%{buildroot}"
cp -a "%{stage}/usr" "%{buildroot}/"
%files
%defattr(-,root,root,-)
/usr/bin/hanmeimei-gpui
/usr/lib/hanmeimei-gpui
/usr/share/applications/hanmeimei-gpui.desktop
/usr/share/icons/hicolor/512x512/apps/hanmeimei-gpui.png
SPEC
rpmbuild -bb --dbpath "$tmp/rpmdb" --define "_topdir $tmp/rpm" --define "stage $root" \
  --define "pkgver $version" --define '__os_install_post %{nil}' "$tmp/desktop.spec"
rpmfile="$prefix-1.x86_64.rpm"
cp "$tmp/rpm/RPMS/x86_64/$rpmfile" "$out/"

cp "$root/usr/share/applications/$id.desktop" "$root/"
cp "$root/usr/share/icons/hicolor/512x512/apps/$id.png" "$root/"
ln -s "$id.png" "$root/.DirIcon"
cp -a "$python" "$root/usr/runtime"
cat >"$root/AppRun" <<'LAUNCH'
#!/bin/sh
set -eu
base=$(CDPATH='' cd -- "$(dirname "$0")" && pwd)
app="$base/usr/lib/hanmeimei-gpui"
export PYTHONDONTWRITEBYTECODE=1
unset PYTHONHOME PYTHONPATH
# Prefer the distro's GI for native tray and D-Bus integration.
if [ "${HANMEIMEI_BUNDLED_PYTHON:-0}" != 1 ] && /usr/bin/python3 -c 'import sys, PIL.Image, packaging, websockets; from gi.repository import Gio, GLib; assert sys.version_info >= (3, 10)' 2>/dev/null; then
    exec "$app/hanmeimei-gpui" "$@"
fi
export HANMEIMEI_BIN="$app/desktop/hanmeimei-desktop"
exec "$base/usr/runtime/bin/python3" -s "$app/desktop_host.py" "$@"
LAUNCH
chmod 755 "$root/AppRun"
cat >"$root/usr/bin/$id" <<'LAUNCH'
#!/bin/sh
exec "$(dirname "$0")/../../AppRun" "$@"
LAUNCH
image="$out/$prefix-x86_64.AppImage"
mksquashfs "$root" "$tmp/fs" -noappend -all-root -no-progress -comp zstd
cat "$runtime" "$tmp/fs" >"$image"
chmod 755 "$image"
(cd "$out"; for f in "$(basename "$deb")" "$rpmfile" "$(basename "$image")"; do sha256sum "$f" >"$f.sha256"; done)
