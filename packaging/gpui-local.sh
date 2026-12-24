#!/bin/sh
set -eu
out="$(realpath -m "$1")"
cd "$(dirname "$0")/.."
[ -x build/primary ] || sh native/build.sh
exec /usr/bin/python3 packaging/gpui.py "$out" "${HANMEIMEI_BIN:-desktop/target/debug/hanmeimei-desktop}"
