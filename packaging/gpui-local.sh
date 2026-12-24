#!/bin/sh
set -eu
out="$(realpath -m "$1")"
cd "$(dirname "$0")/.."
exec bash packaging/native-archive.sh "$out" "${HANMEIMEI_BIN:-desktop/target/debug/hanmeimei-desktop}"
