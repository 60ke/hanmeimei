"""Platform adapters. The GPUI process owns all application windows."""

import os, sys, threading, subprocess
from contextlib import suppress
import translate as tr
from desktop_model import ROOT
from desktop_preferences import save

ICON = ROOT / "assets/hanmeimei/theme-icon.png"
MENU = [
    ("local", "文本翻译"),
    ("shot", "截图翻译"),
    ("ocr", "截图识别"),
    ("selection", "划词助手"),
    ("preferences", "设置"),
    ("quit", "退出"),
]


class Platform:
    def __init__(self, host):
        self.host = host
        host.platform = self
        self.background = False
        self.end = threading.Event()
        self.monitor = None
        self.popup = None
        self.pointer = None
        self.voice_down = False
        self.recording = None

    def stop(self):
        if self.pointer:
            self.pointer.stop()
        for proc in (self.monitor, self.popup):
            if proc and proc.poll() is None:
                proc.terminate()
        self.end.set()
        if self.background and sys.platform == "darwin":
            self.tray.stop()

    def release(self, key):
        if key == "voice":
            self.voice_down = False
            if self.recording and self.recording[0] == "hold":
                self.recording[1].set()

    def dictate(self):
        if self.voice_down:
            return
        self.voice_down = True
        if self.recording:
            if self.recording[0] == "toggle":
                self.recording[1].set()
            return
        if self.host.busy:
            self.host.send(status="请先完成当前任务")
            return
        from desktop_tools import perform

        mode = tr.prefs().get("voice_trigger", "hold")
        stop = threading.Event()
        self.recording = (mode, stop)

        def task():
            try:
                return perform(self.host, "voice", stop)
            finally:
                self.recording = None

        self.host.start(
            task, "松开按键结束录音" if mode == "hold" else "再次按键结束录音"
        )

    def action(self, key):
        try:
            if (
                tr.prefs().get("disable_fullscreen_shortcuts")
                and sys.platform == "linux"
                and key not in ("quit", "preferences", "selection", "toggle-hotkeys")
            ):
                from active_target import fullscreen

                if fullscreen():
                    return
            if key == "quit":
                self.host.quit()
            elif key in ("selection", "toggle-selection", "toggle-hotkeys"):
                self.host.request(
                    dict(action="shortcuts" if key == "toggle-hotkeys" else "selection")
                )
            elif key == "voice" and sys.platform == "linux":
                self.dictate()
            elif key == "preferences":
                self.host.present()
                self.host.send(navigate="settings")
            elif key == "local":
                self.host.present()
            elif key.startswith("language-pair/"):
                _, target, secondary = key.split("/")
                save(target=target, gpui_target=target, secondary_target=secondary)
                self.host.send(target=target)
            else:
                self.host.tool(key)
        except Exception as exc:
            self.host.send(error=str(exc))

    def toggle(self, key, on):
        if key == "shortcuts" and self.host.keys:
            self.host.keys.set_active(on)
        if key == "selection":
            if self.monitor and self.monitor.poll() is None:
                self.monitor.terminate()
            self.monitor = None
            if self.pointer:
                self.pointer.stop()
                self.pointer = None
            if self.popup and self.popup.poll() is None:
                self.popup.terminate()
            if not on:
                return
            if (
                not sys.platform.startswith("linux")
                or os.getenv("DISPLAY")
                and not os.getenv("WAYLAND_DISPLAY")
            ):
                from desktop_portable import portable_selection

                self.pointer = portable_selection(self)
                return
            if not os.environ.get("WAYLAND_DISPLAY") or not tr.PRIMARY.is_file():
                raise RuntimeError(
                    "自动划词浮条需要 Wayland 选区服务，其他系统可使用划词快捷键"
                )
            self.monitor = subprocess.Popen(
                [tr.PRIMARY], stdout=subprocess.PIPE, text=True
            )
            threading.Thread(
                target=self.watch, args=(self.monitor,), daemon=True
            ).start()

    def watch(self, p):
        for line in p.stdout:
            if p is not self.monitor:
                break
            if self.popup and self.popup.poll() is None:
                self.popup.terminate()
            if line.strip() != "show":
                continue
            self.show_selection()

    def show_selection(self):
        cfg = tr.prefs()
        if cfg.get("selection_apps") or cfg.get("selection_filter") == "allow":
            try:
                from active_target import active_application

                app = active_application()
                if not app or (
                    (app in cfg.get("selection_apps", []))
                    != (cfg.get("selection_filter") == "allow")
                ):
                    return
            except Exception:
                return
        if self.popup and self.popup.poll() is None:
            self.popup.terminate()
        import json
        from desktop_preferences import selection_buttons

        opts = json.dumps(
            {
                "vertical": bool(cfg.get("selection_vertical")),
                "buttons": selection_buttons(cfg),
            }
        )
        child = self.popup = subprocess.Popen(
            [os.environ["HANMEIMEI_BIN"], "--selection", opts],
            stdout=subprocess.PIPE,
            text=True,
        )

        from desktop_position import request

        request(child, "cursor", popup=True)

        def listen(child):
            try:
                name = child.communicate(timeout=6)[0].strip()
                if name == "copy-selection":
                    self.host.start(
                        lambda: self.host.perform("copy-selection"), "正在复制"
                    )
                elif name in (
                    "speak",
                    "local-selection",
                    "translate-copy",
                    "replace",
                    "paste",
                ):
                    self.action(name)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()

        threading.Thread(target=listen, args=(child,), daemon=True).start()

    def portable(self):
        # On other desktops pystray uses native Win32/Cocoa menus.
        try:
            import pystray
            from PIL import Image

            def item(key, title):
                return pystray.MenuItem(
                    title, lambda: self.action(key), default=key == "local"
                )

            self.tray = pystray.Icon(
                "hanmeimei",
                Image.open(ICON),
                "韩梅梅",
                pystray.Menu(*(item(k, t) for k, t in MENU)),
            )
            if sys.platform != "darwin":
                self.tray.run_detached()
            self.background = True
        except Exception as exc:
            print("Tray:", exc, file=sys.stderr)
        try:
            from desktop_portable import Shortcuts

            self.host.keys = Shortcuts(self.action)
            if tr.prefs().get("selection_enabled"):
                self.toggle("selection", True)
        except Exception as exc:
            print("Shortcuts:", exc, file=sys.stderr)
        self.host.present()
        if sys.platform == "darwin" and self.background:
            self.tray.run()
        else:
            self.end.wait()
        if self.host.keys:
            self.host.keys.close()
        if self.background and sys.platform != "darwin":
            self.tray.stop()


def linux(host):
    from gi.repository import GLib, Gio

    adapter = Platform(host)
    loop = GLib.MainLoop()
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    name = "org.local.ManggoReplica"
    path = "/org/local/ManggoReplica"
    reply = bus.call_sync(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "RequestName",
        GLib.Variant("(su)", (name, 4)),
        None,
        Gio.DBusCallFlags.NONE,
        2000,
        None,
    )
    if reply.unpack()[0] != 1:
        bus.emit_signal(name, path, name, "Present", GLib.Variant("(s)", ("",)))
        bus.flush_sync(None)
        print("已有实例运行。如需更换版本，请先退出原托盘程序。", file=sys.stderr)
        return

    def receive(bus, sender, path, interface, signal, args):
        host.present()
        if signal == "TranslateText":
            kind, text = args.unpack()
            if kind in (
                "input-translation",
                "selection-translation",
                "screenshot-translation",
            ):
                host.send(input=text, kind=kind)
        elif args.unpack()[0]:
            host.send(navigate="settings")

    for signal in ("Present", "TranslateText"):
        bus.signal_subscribe(
            None, name, signal, path, None, Gio.DBusSignalFlags.NONE, receive
        )
    cfg = tr.prefs()
    from desktop_tray import Tray

    tray = Tray(bus, adapter, MENU, ICON)
    try:
        from desktop_keys import Hotkeys

        actions = {
            "toggle-hotkeys": "启用/禁用所有快捷键",
            "toggle-selection": "启用/禁用划词助手",
            **tr.ACTIONS,
        }
        from profile_options import bindings

        actions.update(bindings(cfg))
        host.keys = Hotkeys(actions, adapter.action)
        host.keys.released = adapter.release
        host.keys.initialize_defaults()
        host.keys.set_active(cfg.get("shortcuts_enabled", True))
    except Exception as exc:
        print("Hotkeys:", exc, file=sys.stderr)
    if cfg.get("selection_enabled"):
        with suppress(OSError, RuntimeError):
            adapter.toggle("selection", True)

    def poll():
        if adapter.end.is_set():
            loop.quit()
            return False
        tray.update(tr.prefs().get("selection_enabled", False))
        return True

    GLib.timeout_add(350, poll)
    if "--background" not in sys.argv and not cfg.get("gpui_background"):
        host.present()
        if cfg.get("open_settings_on_start"):
            host.send(navigate="settings")
    try:
        loop.run()
    finally:
        tray.close()
        if host.keys:
            with suppress(Exception):
                host.keys.close()


def run(host):
    os.umask(0o077)
    if "HANMEIMEI_BIN" not in os.environ:
        filename = "hanmeimei-desktop" + (".exe" if os.name == "nt" else "")
        for base in [
            ROOT / "desktop",
            ROOT / "desktop/target/release",
            ROOT / "desktop/target/debug",
        ]:
            if (base / filename).is_file():
                os.environ["HANMEIMEI_BIN"] = str(base / filename)
                break
    try:
        if sys.platform == "linux" and os.getenv("DBUS_SESSION_BUS_ADDRESS"):
            try:
                linux(host)
                return
            except ImportError as e:
                print(e, file=sys.stderr)
        Platform(host).portable()
    finally:
        host.quit()
        if host.view:
            try:
                host.view.wait(timeout=2)
            except subprocess.TimeoutExpired:
                host.view.kill()
