"""Stage relocatable CPython on Windows and macOS. Linux uses distro GI and Python."""

from pathlib import Path
import subprocess
import sys
import shutil
import tempfile


def prepare(root):
    root = Path(root).resolve()
    if sys.platform not in ("win32", "darwin"):
        raise SystemExit("Only Windows and macOS require the bundled interpreter")
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(
            ["uv", "python", "install", "3.12", "--install-dir", tmp, "--no-bin"],
            check=True,
        )
        (source,) = [
            p
            for p in Path(tmp).glob("cpython-3.12.*")
            if p.is_dir() and not p.is_symlink()
        ]
        shutil.copytree(source, root, symlinks=sys.platform == "darwin")
    exe = root / ("python.exe" if sys.platform == "win32" else "bin/python3")
    subprocess.run(
        [
            "uv",
            "pip",
            "install",
            "--break-system-packages",
            "--python",
            exe,
            "-r",
            "desktop/requirements.txt",
        ],
        check=True,
    )
    subprocess.run(
        [exe, "-c", "import PIL,packaging,websockets,pyperclip,zxingcpp"], check=True
    )


if __name__ == "__main__":
    prepare(sys.argv[1])
