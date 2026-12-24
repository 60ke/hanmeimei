#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../desktop"
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
export CMAKE_BUILD_PARALLEL_LEVEL=${CMAKE_BUILD_PARALLEL_LEVEL:-$CARGO_BUILD_JOBS}
cache="$HOME/.cache/hanmeimei/sherpa"
if [[ -d $cache ]]; then export SHERPA_ONNX_ARCHIVE_DIR=${SHERPA_ONNX_ARCHIVE_DIR:-$cache}; fi
cargo fmt --check
cargo build --locked
cargo test --locked
bin="$(realpath "${CARGO_TARGET_DIR:-target}/debug")"
profile=$(mktemp -d)
trap 'rm -rf "$profile" 2>/dev/null || { sleep 1; rm -rf "$profile"; }' EXIT
export HOME="$profile" XDG_CONFIG_HOME="$profile/config" XDG_DATA_HOME="$profile/data" XDG_CACHE_HOME="$profile/cache"
unset HANMEIMEI_HELPER
for app in hanmeimei-desktop hanmeimei-inference; do
  env PATH=/nonexistent "$bin/$app" --self-test
done
if [[ ${1:-} == --gui ]]; then
  unset WAYLAND_DISPLAY
  export XDG_SESSION_TYPE=x11 XDG_RUNTIME_DIR="$profile"
  cat > "$profile/session.conf" <<'XML'
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <policy context="default"><allow own="*"/><allow send_destination="*"/><allow receive_sender="*"/></policy>
</busconfig>
XML
  dbus-run-session --config-file="$profile/session.conf" -- bash -eu -c '
    Xvfb -displayfd 3 -screen 0 1440x1000x24 -nolisten tcp 3>"$HOME/display" &
    server=$!
    trap "kill $server 2>/dev/null || true" EXIT
    for i in {1..100}; do [[ -s "$HOME/display" ]] && break; sleep .1; done
    test -s "$HOME/display"
    export DISPLAY=:$(cat "$HOME/display")
    "$1" &
    app=$!
    trap "kill $app $server 2>/dev/null || true" EXIT
    window=$(timeout 40 xdotool search --sync --onlyvisible --class "hanmeimei")
    test -n "$window"
    kill -0 "$app"
    xdotool getwindowgeometry "$(head -n1 <<< "$window")"
    xwininfo -root -tree | grep -F "韩梅梅"
    kill "$app"
    wait "$app" || true
  ' bash "$bin/hanmeimei-desktop"
fi
