#!/usr/bin/python3
"""Register this extracted folder in the Linux applications menu without replacing Qt."""

import os
from pathlib import Path

base = Path(__file__).resolve().parent
target = (
    Path(os.environ.get("XDG_DATA_HOME", Path.home() / ".local/share"))
    / "applications/hanmeimei-gpui.desktop"
)
if target.exists() and "X-Hanmeimei-GPUI=true" not in target.read_text():
    raise SystemExit("同名桌面项已存在，未修改")
if any(char in str(base) for char in "\r\n"):
    raise SystemExit("请使用不含换行符的目录")
binary = str(base / "hanmeimei-gpui").replace("%", "%%")
for char in ("\\", '"', "$", "`"):
    binary = binary.replace(char, "\\" + char)
binary = binary.replace("\\", "\\\\")
icon = str(base / "assets/hanmeimei/theme-icon.png").replace("\\", "\\\\")
target.parent.mkdir(parents=True, exist_ok=True)
target.write_text(
    f"""[Desktop Entry]
Type=Application
Name=韩梅梅
Comment=翻译、划词与截图识别
Exec="{binary}"
Icon={icon}
StartupWMClass=hanmeimei-gpui
Categories=Utility;
Terminal=false
X-Hanmeimei-GPUI=true
""",
    encoding="utf-8",
)
print(target)
