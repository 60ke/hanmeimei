#!/bin/sh
cd "$(dirname "$0")" || exit 1
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"
if [ -x runtime/bin/python3 ]; then exec runtime/bin/python3 desktop_host.py "$@"; fi
exec python3 desktop_host.py "$@"
