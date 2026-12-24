"""Use a private bus from dbus-run-session. No running user's desktop is registered."""

import sys, subprocess
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from gi.repository import Gio, GLib
from desktop_tray import Tray
from desktop_platform import Platform, MENU, ICON
from desktop_host import Host

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
host = Host()
host.view = True
adapter = Platform(host)
tray = Tray(bus, adapter, MENU, ICON)


def call(method, *args):
    proc = subprocess.Popen(
        [
            "gdbus",
            "call",
            "--session",
            "--dest",
            bus.get_unique_name(),
            "--object-path",
            "/Menu",
            "--method",
            "com.canonical.dbusmenu." + method,
            *args,
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    while proc.poll() is None:
        GLib.MainContext.default().iteration(False)
    text, err = proc.communicate()
    assert proc.returncode == 0, err
    return text


layout = call("GetLayout", "0", "1", "[]")
assert layout.count("'label'") == 6 and all(title in layout for _, title in MENU), (
    layout
)
tray.update(True)
assert "<1>" in call("GetProperty", "4", "toggle-state")
seen = []
adapter.action = lambda key: seen.append(key)
call("Event", "3", "clicked", "<0>", "0")
GLib.MainContext.default().iteration(False)
assert seen == ["ocr"], seen
tray.close()
print("PASS six menu entries, state refresh, OCR dispatch")
