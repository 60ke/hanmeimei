"""Find system fonts without assuming optional CJK packs are installed."""

import os
import subprocess
import sys
from pathlib import Path


def font_path():
    if sys.platform == "darwin":
        fonts = Path("/System/Library/Fonts")
        choices = [
            fonts / "PingFang.ttc",
            fonts / "STHeiti Light.ttc",
            fonts / "Hiragino Sans GB.ttc",
            fonts / "Supplemental/Arial Unicode.ttf",
            Path("/Library/Fonts/Arial Unicode.ttf"),
            *Path("/System/Library/AssetsV2").glob(
                "com_apple_MobileAsset_Font*/**/PingFang*.ttc"
            ),
            fonts / "Helvetica.ttc",
        ]
    elif sys.platform == "win32":
        fonts = Path(os.getenv("WINDIR", "C:/Windows")) / "Fonts"
        choices = [
            fonts / f for f in ("msyh.ttc", "simhei.ttf", "simsun.ttc", "arial.ttf")
        ]
    else:
        choices = [
            Path(
                subprocess.check_output(
                    ["fc-match", "-f", "%{file}", "sans:lang=zh"], text=True
                )
            )
        ]
    for path in choices:
        if path.is_file():
            return str(path)
    raise ValueError("缺少可用字体，请安装中文字体后重试")
