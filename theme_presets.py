"""Shared visual tokens for the current desktop and the Rust renderer."""
import json
from pathlib import Path

PRESETS = {p["id"]: p for p in json.loads(
    (Path(__file__).parent / "desktop/themes.json").read_text(encoding="utf8"))}

def preset(key):
    return PRESETS.get(key, PRESETS["native"])

def select_theme(app, cfg):
    p = preset(cfg.get("ui_preset"))
    app.setProperty("hanmeimeiPreset", p["id"])
    return p
