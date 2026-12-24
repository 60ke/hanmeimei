"""System bindings outside KDE. Only user-configured key chords dispatch actions."""

import os, time
import translate as tr
from desktop_preferences import save


class Shortcuts:
    def __init__(self, callback):
        self.callback = callback
        self.actions = {
            **tr.ACTIONS,
            "toggle-hotkeys": "开关全部快捷键",
            "toggle-selection": "开关划词助手",
        }
        from profile_options import bindings

        self.actions.update(bindings(tr.prefs()))
        self.keys = tr.prefs().get(
            "portable_keys",
            dict(
                local="Alt+G",
                shot="Alt+C",
                ocr="Alt+X",
                capture="Alt+Z",
                **{"local-selection": "Alt+D"},
            ),
        )
        self.listener = None
        self.set_active(tr.prefs().get("shortcuts_enabled", True))

    def register(self, key, label):
        self.actions[key] = label

    def remove(self, key):
        self.bind(key, "")
        self.actions.pop(key, None)

    def text(self, key):
        return self.keys.get(key, "")

    def bind(self, key, text):
        if text and (
            "+" not in text
            or text.lower() in ("ctrl+v", "meta+v", "ctrl+shift+v", "shift+insert")
        ):
            raise ValueError("请使用未被系统占用的组合键")
        if text and any(
            k != key and v.lower() == text.lower() for k, v in self.keys.items()
        ):
            raise ValueError("快捷键重复")
        previous = self.keys.copy()
        self.keys[key] = text
        try:
            self.set_active(self.active)
        except Exception:
            self.keys = previous
            self.set_active(self.active)
            raise
        save(portable_keys=self.keys)

    def close(self):
        if self.listener:
            self.listener.stop()
            self.listener = None

    def set_active(self, on):
        from pynput.keyboard import GlobalHotKeys

        self.active = on

        def chord(text):
            return "+".join(
                k if len(k) == 1 else "<" + ("cmd" if k == "meta" else k) + ">"
                for k in text.lower().split("+")
            )

        binds = {
            chord(v): lambda action=k: self.callback(action)
            for k, v in self.keys.items()
            if v and (on or k == "toggle-hotkeys")
        }
        listener = GlobalHotKeys(binds) if binds else None
        self.close()
        if listener:
            listener.start()
        self.listener = listener


def portable_selection(adapter):
    from pynput.mouse import Listener, Button

    origin = None
    last = None

    def click(x, y, button, pressed):
        nonlocal origin, last
        if button != Button.left:
            return
        if pressed:
            origin = (x, y)
        elif origin and abs(x - origin[0]) + abs(y - origin[1]) >= 10:
            adapter.show_selection()
            last = None
        else:
            now = time.monotonic()
            if (
                last
                and now - last[0] < 0.42
                and abs(x - last[1]) + abs(y - last[2]) < 6
                and tr.prefs().get("selection_double", True)
            ):
                adapter.show_selection()
                last = None
            else:
                last = (now, x, y)

    listener = Listener(on_click=click)
    listener.start()
    return listener


def win_capture(path):
    import ctypes
    from PIL import ImageGrab, Image

    api = ctypes.windll.user32
    old = api.GetClipboardSequenceNumber()
    os.startfile("ms-screenclip:")
    for _ in range(240):
        time.sleep(0.15)
        if api.GetClipboardSequenceNumber() == old:
            continue
        image = ImageGrab.grabclipboard()
        if isinstance(image, Image.Image):
            image.save(path)
            return
    raise ValueError("未取得新的截图片段")
