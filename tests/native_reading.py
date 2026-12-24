"""Regression checks for the desktop reading pane and missing PaddleOCR runtime."""

import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
profile = TemporaryDirectory()
os.environ.update(XDG_CONFIG_HOME=profile.name, XDG_DATA_HOME=profile.name)
import desktop_preferences as prefs
from desktop_words import lookup
import translate
import paddle_recognize

entry = lookup("Future")
assert (
    entry["word"] == "future"
    and entry["us"]
    and entry["uk"]
    and entry["us"] != entry["uk"]
)
assert lookup("notawordzyx")["meaning"] == ""
assert prefs.reading("source_size:1")["source_size"] == 17
assert prefs.reading("result_size:-1")["result_size"] == 17
assert prefs.reading("source_font:Sans")["source_font"] == "Sans"
assert prefs.reading("mode:dark")["mode"] == "dark"
assert "word_hidden" not in prefs.presentation()
if sys.platform == "linux":
    assert prefs.reading("login")["login"]
    assert not prefs.reading("login")["login"]
    with (
        patch.object(paddle_recognize, "ROOT", Path(profile.name)),
        patch.object(translate, "system_ocr", return_value="Hello") as fallback,
    ):
        assert translate.recognize("test.png") == "Hello"
        assert (
            translate.recognize("test.png", True, engine_override="paddle") == "Hello"
        )
        assert fallback.call_args.args[-1] is True
print("PASS IPA tables, settings persistence and OCR fallback")
