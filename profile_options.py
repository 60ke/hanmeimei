"""Qt-free validators shared with the old settings importer."""

from languages import LANGUAGES, CODES

# Keep this catalog in editor construction order so new installs match the reference toolbar.
TOOLS = [
    ("选区", "edit-select", "⌖"),
    ("矩形", "draw-rectangle", "□"),
    ("椭圆", "draw-ellipse", "○"),
    ("线条", "draw-line", "╱"),
    ("箭头", "draw-arrow", "↗"),
    ("画笔", "draw-freehand", "✎"),
    ("高亮", "draw-highlight", "▧"),
    ("文字", "draw-text", "T"),
    ("数字标注", "format-list-ordered", "①"),
    ("马赛克", "pixelart-trace", "▦"),
    ("裁剪", "transform-crop", "⌗"),
    ("撤销", "edit-undo", "↶"),
    ("重做", "edit-redo", "↷"),
    ("滚动截图", "view-list-text", "↕"),
    ("识别文字", "edit-select-text", "T"),
    ("识别二维码和条形码", "view-barcode-qr", "▥"),
    ("翻译全文", "applications-education-language", "译"),
    ("原图翻译", "image", "图"),
    ("AI 看图", "document-preview", "AI"),
    ("贴图", "window-pin", "⚑"),
    ("保存图片", "document-save", "⇓"),
    ("复制图片", "edit-copy", "▣"),
    ("原图", "image-x-generic", "原"),
    ("译图", "document-preview", "译"),
    ("显示文字层", "view-visible", "文"),
    ("更多", "view-more-symbolic", "⋯"),
    ("关闭", "window-close", "×"),
]
TOOL_NAMES = [t[0] for t in TOOLS]
MIME = "application/x-manggo-screenshot-tool"


def normalize(config):
    main = []
    more = []
    if not isinstance(config, dict):
        config = {}
    for name, dest in (("toolbar", main), ("more", more)):
        items = config.get(name, [])
        if not isinstance(items, list):
            continue
        for tool in items:
            if (
                tool in TOOL_NAMES
                and tool not in main + more
                and (dest is main or tool != "更多")
            ):
                dest.append(tool)
    main.extend(t for t in TOOL_NAMES if t not in main + more)
    return {"toolbar": main, "more": more}


NAMES = dict((tag, name) for name, tag in LANGUAGES)


def action_name(primary, fallback):
    return "language-pair/" + primary + "/" + fallback


def bindings(config):
    actions = {}
    for entry in config.get("language_pairs", []):
        if not isinstance(entry, list) or len(entry) != 2:
            continue
        primary, fallback = entry
        if primary in CODES and fallback in CODES and primary != fallback:
            actions[action_name(primary, fallback)] = (
                NAMES[primary] + " / " + NAMES[fallback]
            )
    return actions
