"""Per-user login entry for the GPUI launcher, independent of the legacy client."""

import os
import plistlib
import sys
from pathlib import Path

from backup_tools import atomic_write

ROOT = Path(__file__).resolve().parent


def entry():
    if sys.platform == "darwin":
        return Path.home() / "Library/LaunchAgents/io.github.60ke.hanmeimei.plist"
    if sys.platform == "win32":
        return (
            Path(os.environ["APPDATA"])
            / "Microsoft/Windows/Start Menu/Programs/Startup/Hanmeimei.cmd"
        )
    return (
        Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
        / "autostart/hanmeimei-gpui.desktop"
    )


def toggle():
    path = entry()
    if path.exists():
        path.unlink()
        return
    if sys.platform == "darwin":
        data = plistlib.dumps(
            dict(
                Label=path.stem,
                ProgramArguments=[str(ROOT / "hanmeimei.command")],
                RunAtLoad=True,
            )
        )
    elif sys.platform == "win32":
        command = str(ROOT / "hanmeimei.cmd").replace("%", "%%")
        data = f'@echo off\r\nchcp 65001 >nul\r\ncall "{command}"\r\n'.encode()
    else:
        exe = os.environ.get("APPIMAGE") or str(ROOT / "hanmeimei-gpui")
        if any(ch in exe for ch in "\r\n"):
            raise ValueError("启动路径包含换行")
        exe = (
            exe.replace("%", "%%")
            .replace("\\", "\\\\")
            .replace('"', '\\"')
            .replace("$", "\\$")
            .replace("`", "\\`")
        )
        data = f'[Desktop Entry]\nType=Application\nName=韩梅梅\nExec="{exe}"\nIcon=hanmeimei-gpui\n'.encode()
    path.parent.mkdir(parents=True, exist_ok=True)
    atomic_write(path, data)
