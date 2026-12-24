"""KDE global shortcuts without Qt bindings."""

from gi.repository import Gio, GLib

DEST = "org.kde.kglobalaccel"
IFACE = "org.kde.KGlobalAccel"
COMPONENT = "org.kde.kglobalaccel.Component"

RESERVED = {"Ctrl+V", "Ctrl+Shift+V", "Meta+V", "Shift+Ins", "Shift+Insert"}


class Hotkeys:
    def __init__(self, actions, callback, component="manggoreplica"):
        self.actions = dict(actions)
        self.callback = callback
        self.component = component
        self.keys = {}
        self.released = None
        self.active = True
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        for action in self.actions:
            ident = self.ident(action)
            self.call("doRegister", "(as)", (ident,))
            self.keys[action] = self.call("setShortcut", "(asaiu)", (ident, [], 2))[0]
        self.subscription = self.bus.signal_subscribe(
            DEST,
            COMPONENT,
            "globalShortcutPressed",
            None,
            component,
            Gio.DBusSignalFlags.NONE,
            self.on_activation,
        )

        self.release_subscription = self.bus.signal_subscribe(
            DEST,
            COMPONENT,
            "globalShortcutReleased",
            None,
            component,
            Gio.DBusSignalFlags.NONE,
            self.on_release,
        )

    def on_release(self, bus, sender, path, interface, member, parameters):
        _, action, _ = parameters.unpack()
        if self.released:
            GLib.idle_add(lambda: self.released(action))

    def initialize_defaults(self):
        # KDE saves an explicit empty shortcut. Remember initialization separately
        # so clearing a key or declining an occupied binding survives restart.
        import translate

        marker = translate.CONFIG / "default-shortcuts-v1"
        if marker.exists():
            return
        for action, key in (
            ("local", "Alt+G"),
            ("local-selection", "Alt+D"),
            ("capture", "Alt+Z"),
            ("ocr", "Alt+X"),
            ("shot", "Alt+C"),
        ):
            if action in self.keys and not self.keys[action]:
                try:
                    self.bind(action, key)
                except (ValueError, GLib.Error):
                    pass
        translate.CONFIG.mkdir(parents=True, exist_ok=True)
        marker.touch(mode=0o600, exist_ok=True)

    def register(self, action, label):
        if action in self.actions:
            return
        self.actions[action] = label
        ident = self.ident(action)
        self.call("doRegister", "(as)", (ident,))
        self.keys[action] = self.call("setShortcut", "(asaiu)", (ident, [], 2))[0]
        if not self.active:
            self.call("setInactive", "(as)", (ident,))

    def remove(self, action):
        self.call("unRegister", "(as)", (self.ident(action),))
        del self.actions[action], self.keys[action]

    def ident(self, action):
        return [self.component, action, "韩梅梅", self.actions[action]]

    def call(self, method, signature, values):
        reply = self.bus.call_sync(
            DEST,
            "/kglobalaccel",
            IFACE,
            method,
            GLib.Variant(signature, values),
            None,
            Gio.DBusCallFlags.NONE,
            3000,
            None,
        )
        return reply.unpack()

    def on_activation(self, bus, sender, path, interface, member, parameters):
        _, action, _ = parameters.unpack()
        if (self.active or action == "toggle-hotkeys") and action in self.actions:
            GLib.idle_add(lambda: self.callback(action))

    modifiers = {
        "Ctrl": 0x04000000,
        "Alt": 0x08000000,
        "Shift": 0x02000000,
        "Meta": 0x10000000,
    }

    def text(self, action):
        if not self.keys[action]:
            return ""
        value = self.keys[action][0]
        key = value & 0x01FFFFFF
        name = (
            chr(key)
            if 32 <= key <= 126
            else (
                "F" + str(key - 0x01000030 + 1)
                if 0x01000030 <= key <= 0x01000052
                else hex(key)
            )
        )
        return "+".join([k for k, v in self.modifiers.items() if value & v] + [name])

    def bind(self, action, text):
        values = []
        if text:
            parts = [x.strip() for x in text.split("+")]
            if len(parts) < 2:
                raise ValueError("请使用带修饰键的组合键")
            flags = 0
            for name in parts[:-1]:
                key = name.title()
                if key not in self.modifiers:
                    raise ValueError("支持 Ctrl、Alt、Shift、Meta")
                flags |= self.modifiers[key]
            name = parts[-1].upper()
            if len(name) == 1 and name.isascii() and name.isalnum():
                key = ord(name)
            elif (
                name.startswith("F") and name[1:].isdigit() and 1 <= int(name[1:]) <= 35
            ):
                key = 0x01000030 + int(name[1:]) - 1
            else:
                raise ValueError("请使用英文字母、数字或功能键")
            code = flags | key
            if name == "V" and flags in (0x04000000, 0x06000000, 0x10000000):
                raise ValueError("此组合键保留给系统粘贴")
            owner = self.call("action", "(i)", (code,))[0]
            if owner and owner[:2] != self.ident(action)[:2]:
                raise ValueError("快捷键已被占用：" + (owner[-1] or owner[0]))
            values = [code]
        actual = self.call("setShortcut", "(asaiu)", (self.ident(action), values, 6))[0]
        self.keys[action] = actual
        if not self.active and action != "toggle-hotkeys":
            self.call("setInactive", "(as)", (self.ident(action),))
        if actual != values:
            raise ValueError("系统未接受该快捷键")

    def set_active(self, enabled):
        if self.active == enabled:
            return
        for action in self.actions:
            if action == "toggle-hotkeys":
                continue
            ident = self.ident(action)
            if enabled:
                self.call("doRegister", "(as)", (ident,))
                self.keys[action] = self.call("setShortcut", "(asaiu)", (ident, [], 2))[
                    0
                ]
            else:
                self.call("setInactive", "(as)", (ident,))
        self.active = enabled

    def close(self):
        self.bus.signal_unsubscribe(self.subscription)
        self.bus.signal_unsubscribe(self.release_subscription)
        for action in self.actions:
            self.call("setInactive", "(as)", (self.ident(action),))
