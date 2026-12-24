"""StatusNotifierItem and DBusMenu for Linux. Plasma draws the system menu."""

from gi.repository import Gio, GLib
from PIL import Image
import translate

ITEM = "org.kde.StatusNotifierItem"
MENU_IFACE = "com.canonical.dbusmenu"
WATCHER = "org.kde.StatusNotifierWatcher"
V = GLib.Variant


def interface(name, properties, methods, signals):
    def args(signature, direction):
        return "".join(f'<arg type="{t}" direction="{direction}"/>' for t in signature)

    xml = '<node><interface name="' + name + '">'
    for key, value in properties.items():
        xml += (
            f'<property name="{key}" type="{value.get_type_string()}" access="read"/>'
        )
    for key, (inputs, outputs) in methods.items():
        xml += (
            f'<method name="{key}">{args(inputs, "in")}{args(outputs, "out")}</method>'
        )
    for key, types in signals.items():
        xml += f'<signal name="{key}">{args(types, "out")}</signal>'
    return Gio.DBusNodeInfo.new_for_xml(xml + "</interface></node>").interfaces[0]


class Tray:
    def __init__(self, bus, platform, actions, icon):
        self.bus = bus
        self.platform = platform
        self.actions = actions
        self.enabled = translate.prefs().get("selection_enabled", False)
        self.revision = 1
        with Image.open(icon) as src:
            pixmaps = [
                (
                    s,
                    s,
                    bytes(
                        component
                        for r, g, b, a in src.convert("RGBA")
                        .resize((s, s), Image.Resampling.LANCZOS)
                        .getdata()
                        for component in (a, r, g, b)
                    ),
                )
                for s in (16, 22, 32, 48, 64)
            ]
        self.item = {
            "Category": V("s", "ApplicationStatus"),
            "Id": V("s", "hanmeimei"),
            "Title": V("s", "韩梅梅"),
            "Status": V("s", "Active"),
            "IconName": V("s", ""),
            "IconPixmap": V("a(iiay)", pixmaps),
            "Menu": V("o", "/Menu"),
            "ItemIsMenu": V("b", False),
            "WindowId": V("u", 0),
            "ToolTip": V("(sa(iiay)ss)", ("", [], "韩梅梅", "文本翻译")),
        }
        self.menu = {
            "Version": V("u", 4),
            "TextDirection": V("s", "ltr"),
            "Status": V("s", "normal"),
            "IconThemePath": V("as", []),
        }
        self.reg = []
        for path, name, props, methods, signals in [
            (
                "/StatusNotifierItem",
                ITEM,
                self.item,
                {
                    "Activate": ("ii", []),
                    "SecondaryActivate": ("ii", []),
                    "ContextMenu": ("ii", []),
                    "Scroll": ("is", []),
                },
                {"NewIcon": []},
            ),
            (
                "/Menu",
                MENU_IFACE,
                self.menu,
                {
                    "GetLayout": (["i", "i", "as"], ["u", "(ia{sv}av)"]),
                    "GetGroupProperties": (["ai", "as"], ["a(ia{sv})"]),
                    "GetProperty": ("is", "v"),
                    "Event": ("isvu", []),
                    "EventGroup": (["a(isvu)"], ["ai"]),
                    "AboutToShow": ("i", "b"),
                    "AboutToShowGroup": (["ai"], ["ai", "ai"]),
                },
                {
                    "LayoutUpdated": "ui",
                    "ItemsPropertiesUpdated": ["a(ia{sv})", "a(ias)"],
                },
            ),
        ]:
            info = interface(name, props, methods, signals)
            self.reg.append(
                bus.register_object(
                    path,
                    info,
                    self.call,
                    lambda conn, sender, obj, iface, key: (
                        self.item if iface == ITEM else self.menu
                    ).get(key),
                    None,
                )
            )
        self.watch = Gio.bus_watch_name_on_connection(
            bus, WATCHER, Gio.BusNameWatcherFlags.NONE, self.register, self.offline
        )

    def register(self, conn, name, owner):
        try:
            conn.call_sync(
                WATCHER,
                "/StatusNotifierWatcher",
                WATCHER,
                "RegisterStatusNotifierItem",
                V("(s)", ("/StatusNotifierItem",)),
                None,
                Gio.DBusCallFlags.NONE,
                1800,
                None,
            )
            self.platform.background = True
        except GLib.Error:
            self.offline(conn, name)

    def offline(self, *_):
        self.platform.background = False
        if not self.platform.host.view and not self.platform.host.closed:
            self.platform.host.present()

    def update(self, enabled):
        if enabled == self.enabled:
            return
        self.enabled = enabled
        self.revision += 1
        self.bus.emit_signal(
            None, "/Menu", MENU_IFACE, "LayoutUpdated", V("(ui)", (self.revision, 0))
        )

    def props(self, i, names=()):
        if i == 0:
            props = {"children-display": V("s", "submenu")}
        elif 1 <= i <= len(self.actions):
            key, label = self.actions[i - 1]
            props = {
                "label": V("s", label),
                "visible": V("b", True),
                "enabled": V("b", True),
            }
            if key == "selection":
                props.update(
                    {
                        "toggle-type": V("s", "checkmark"),
                        "toggle-state": V("i", int(self.enabled)),
                    }
                )
        else:
            props = {}
        return {k: v for k, v in props.items() if not names or k in names}

    def dispatch(self, i, event, *_):
        if event == "clicked" and 1 <= i <= len(self.actions):
            GLib.idle_add(self.platform.action, self.actions[i - 1][0])

    def call(self, conn, sender, obj, iface, method, params, inv):
        args = params.unpack()
        result = None
        if iface == ITEM:
            if method in ("Activate", "SecondaryActivate"):
                key = translate.prefs().get("tray_action", "input")
                GLib.idle_add(
                    self.platform.action,
                    {"input": "local", "open-settings": "preferences"}.get(key, key),
                )
        elif method == "GetLayout":
            parent, depth, names = args
            children = (
                [
                    V("(ia{sv}av)", (i, self.props(i, names), []))
                    for i in range(1, len(self.actions) + 1)
                ]
                if parent == 0 and depth != 0
                else []
            )
            result = V(
                "(u(ia{sv}av))",
                (self.revision, (parent, self.props(parent, names), children)),
            )
        elif method == "GetGroupProperties":
            ids, names = args
            result = V(
                "(a(ia{sv}))",
                (
                    [
                        (i, self.props(i, names))
                        for i in (ids or range(1, len(self.actions) + 1))
                    ],
                ),
            )
        elif method == "GetProperty":
            result = V("(v)", (self.props(args[0]).get(args[1], V("s", "")),))
        elif method == "AboutToShow":
            result = V("(b)", (False,))
        elif method == "AboutToShowGroup":
            result = V("(aiai)", ([], []))
        elif method == "Event":
            self.dispatch(*args)
        elif method == "EventGroup":
            for event in args[0]:
                self.dispatch(*event)
            result = V("(ai)", ([],))
        inv.return_value(result)

    def close(self):
        Gio.bus_unwatch_name(self.watch)
        for reg in self.reg:
            self.bus.unregister_object(reg)
