"""Exercise live preset changes and reopening settings with disposable data."""
import sys
import tempfile
from pathlib import Path
from PyQt6.QtWidgets import QApplication, QComboBox
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from settings_ui import SettingsWindow
from settings_style import colors
from theme_presets import PRESETS

app = QApplication([])
with tempfile.TemporaryDirectory() as tmp:
    def settings():
        window = SettingsWindow(directory=Path(tmp))
        box = next(b for b in window.findChildren(QComboBox)
                   if b.accessibleName() == "界面主题")
        return window, box

    window, box = settings()
    assert box.currentData() == "native"
    for key in ("focus", "reading", "mint", "native", "paper"):
        box.setCurrentIndex(box.findData(key))
        app.processEvents()
        assert window.preferences()["ui_preset"] == key
        assert colors()["active"] == "#" + PRESETS[key]["active"], (key, colors())
    window.close()
    window, box = settings()
    assert box.currentData() == "paper"
    window.close()
print("Five live presets and persistence passed")

from unittest.mock import patch
from app import Translator
from general_settings import apply_appearance
from PyQt6.QtWidgets import QSystemTrayIcon
import os
with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, {"XDG_DATA_HOME": tmp}), \
     patch("translate.prefs", return_value={}), patch("hotkeys.Hotkeys"), \
     patch("selection.SelectionBar"), patch.object(QSystemTrayIcon, "show"):
    main = Translator()
    assert len([a for a in main.tray.contextMenu().actions() if not a.isSeparator()]) == 6
    main.show()
    main.result.setPlainText("保留译文")
    main.disclosure.setChecked(True)
    main.resize(900, 460)
    apply_appearance(app, {"ui_preset": "reading"})
    app.processEvents()
    assert main.editor_row.indexOf(main.result) == 1
    main.resize(460, 465)
    app.processEvents()
    assert main.editor_row.indexOf(main.result) == -1
    assert main.result.isVisible() and main.result.toPlainText() == "保留译文"
    main.hide()
print("Tray and responsive translation layout passed")
