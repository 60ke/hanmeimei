"""Verify preference compatibility, editor state and exports without user data."""

import os, sys, tempfile
from pathlib import Path
from unittest.mock import patch
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.modules["PyQt6"] = None
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    os.environ.update(XDG_CONFIG_HOME=tmp, XDG_DATA_HOME=tmp)
    from desktop_host import Host
    import desktop_preferences as p, translate as tr
    from desktop_locale import LOCALES

    host = Host()
    for name, code in LOCALES:
        p.change(host, "locale", "locale:" + code, {})
        assert tr.prefs()["ui_language"] == code
        if code == "en":
            assert p.presentation()["captions"]["复制"] == "Copy"
    for key in ["hide_source", "hide_languages", "close_on_blur", "gpui_enter"]:
        p.change(host, "appearance", "appearance:" + key, {})
        assert tr.prefs()[key]
    p.change(host, "toolbar", "movebar:toolbar/1", {})
    assert p.presentation()["toolbar"]["more"] == ["矩形"]
    p.change(host, "toolbar", "resetbar", {})
    assert not p.presentation()["toolbar"]["more"]
    for name in ["effects", "toolbar", "locale"]:
        assert p.sections(host, name)["buttons"]
    path = root / "img.png"
    Image.new("RGB", (160, 100), "red").save(path)
    host.file("editor", [path])
    source = host.image

    def overlay(src, dest, translate):
        Image.new("RGB", (160, 100), "blue").save(dest)

    with patch.object(tr, "overlay", overlay):
        translated = host.picture("overlay")["image"]
        assert host.picture("source")["image"] == str(source)
        assert host.picture("translated")["image"] == translated
    p.save(
        screenshotEffects=dict(roundedCorners=True, shadow=True, shadowSize=5),
        imageExport=dict(quickSave=True, directory=tmp, format="jpg"),
    )
    host.picture("quick")
    with Image.open(next(root.glob("*.jpg"))) as im:
        assert im.size == (180, 120)
    with Image.open(host.picture("copy")["copy_path"]) as im:
        assert im.mode == "RGBA"
    host.file("saveimage", [root / "export.webp"])
    with Image.open(root / "export.webp") as im:
        assert im.format == "WEBP"
    from backup_tools import public_options
    from desktop_position import placement

    for page, cmd in [
        ("selectionbar", "assist:speak"),
        ("selectionbar", "vertical"),
        ("selectionbar", "display:both"),
        ("typography", "accent:green"),
        ("typography", "fontscale:large"),
        ("placement", "position:selection_position/cursor"),
    ]:
        p.change(host, page, cmd, {})
    p.change(host, "selectionbar", "submit", dict(dx="-24", dy="32"))
    assert "speak" in dict(p.selection_buttons(tr.prefs()))
    assert p.presentation()["accent"] == 0x008236 and p.presentation()["scale"] > 1
    assert "p.x+(-24)" in placement("cursor", tr.prefs())
    assert public_options(tr.prefs())["selection_actions"]["朗读"]
    assert not public_options(
        {"voice_api_key": "synthetic", "voice_endpoint": "https://example.invalid"}
    )
    assert p.sections(host, "selectionbar")["buttons"]
    assert p.sections(host, "typography")["buttons"]
    host.quit()
print(
    "PASS language switching, window settings, tool layout, original and translation, PNG/JPEG/WebP"
)
