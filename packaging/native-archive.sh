#!/usr/bin/env bash
set -euo pipefail
out=$1
bin=$2
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$(dirname "$out")"
out="$(cd "$(dirname "$out")" && pwd)/$(basename "$out")"
app="$stage/hanmeimei-gpui"
mkdir -p "$app/assets/hanmeimei" "$app/licenses"
cp assets/hanmeimei/theme-icon.png "$app/assets/hanmeimei/"
cp LICENSE desktop/README.md "$app/"
find vendor/ipa -type f ! -name '*.gz' -exec cp {} "$app/licenses/" \;
case "$out" in
  *.zip) name=hanmeimei.exe ;;
  *macOS*) name=hanmeimei.command ;;
  *) name=hanmeimei-gpui ;;
esac
cp "$bin" "$app/$name"
suffix=""
if [[ "$out" == *.zip ]]; then suffix=.exe; fi
worker="hanmeimei-inference$suffix"
cp "$(dirname "$bin")/$worker" "$app/$worker"
chmod +x "$app/$worker"
"$app/$worker" --self-test
chmod +x "$app/$name"
if find "$app" -type f | grep -Ei '\.(py[cw]?|m?js|node)$|/(python[0-9.]*|node)(\.exe)?$'; then exit 1; fi
"$app/$name" --self-test
if [[ "$out" == *.zip ]]; then
 (cd "$stage"; 7z a -tzip "$(cygpath -w "$out")" hanmeimei-gpui >/dev/null)
else
 tar czf "$out" -C "$stage" hanmeimei-gpui
fi
(cd "$(dirname "$out")"; if command -v sha256sum >/dev/null; then sha256sum "$(basename "$out")"; else shasum -a 256 "$(basename "$out")"; fi) > "$out.sha256"
