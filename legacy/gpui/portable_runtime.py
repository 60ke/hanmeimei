"""Stage relocatable CPython for AppImage, Windows and macOS."""

from pathlib import Path
import subprocess
import sys
import shutil
import tempfile


def prepare(root, arm=False):
    root = Path(root).resolve()
    if sys.platform not in ("win32", "darwin", "linux"):
        raise SystemExit("Unsupported runtime platform")
    version = "cpython-3.12-macos-aarch64-none" if arm else "3.12"
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(
            ["uv", "python", "install", version, "--install-dir", tmp, "--no-bin"],
            check=True,
        )
        (source,) = [
            p
            for p in Path(tmp).glob("cpython-3.12.*")
            if p.is_dir() and not p.is_symlink()
        ]
        shutil.copytree(source, root, symlinks=sys.platform != "win32")
    if arm:
        subprocess.run(
            [
                "uv",
                "pip",
                "install",
                "--only-binary",
                ":all:",
                "--python-platform",
                "aarch64-apple-darwin",
                "--python-version",
                "3.12",
                "--target",
                root / "lib/python3.12/site-packages",
                "-r",
                "desktop/requirements.txt",
            ],
            check=True,
        )
        return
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
        [exe, "-c", "import PIL,packaging,websockets" + ("" if sys.platform == "linux" else ",pyperclip,zxingcpp")], check=True
    )


if __name__ == "__main__":
    prepare(sys.argv[1], "--arm" in sys.argv)
