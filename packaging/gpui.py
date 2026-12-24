"""Build the portable GPUI distribution from an explicit allow-list, without user data."""

import os, shutil, sys, tarfile, tempfile, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULES = """provider_prompts model_download original_backup original_history original_plugin_backup original_service_backup
active_target profile_options capture_api asr_models backup_tools copy_notification english_dictionary focused_edit glossary_terms
language_detection language_options languages network offline overlay_layout paddle_recognize plugin_broker
plugin_choice plugin_diagnostics plugin_legacy plugin_runtime plugin_storage plugin_updates plugin_websocket
plugins_ui profile_lock qwen_recognize records scroll_mosaic service_options service_order service_regions
services_ui speech_cloud speech_service theme_presets translate translation_preferences vendor_services
vendor_speech vocabulary_sync voice_options webdav_backup wordbook""".split()
FILES = [
    "LICENSE",
    "language_catalog.json",
    "ui_captions.json",
    "asr_models.json",
    "plugin_legacy.js",
    "plugin_translate.js",
    "desktop/hy-worker.mjs",
    "desktop/themes.json",
    "desktop/requirements.txt",
    "assets/hanmeimei/theme-icon.png",
]


def build(out, binary):
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp) / "hanmeimei-gpui"
        files = (
            FILES
            + [m + ".py" for m in MODULES]
            + [p.name for p in ROOT.glob("desktop_*.py")]
        )
        if sys.platform == "linux":
            files += ["build/primary", "hanmeimei-gpui", "register-gpui.py"]
        if sys.platform == "darwin":
            files += ["hanmeimei.command"]
        if sys.platform == "win32":
            files += ["hanmeimei.cmd"]
        for name in files:
            dest = folder / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / name, dest)
        shutil.copytree(
            ROOT / "vendor",
            folder / "vendor",
            ignore=shutil.ignore_patterns("__pycache__", "*.pyc"),
        )
        shutil.copy2(ROOT / "desktop/README.md", folder / "使用说明.md")
        shutil.copy2(
            binary,
            folder
            / "desktop"
            / ("hanmeimei-desktop.exe" if os.name == "nt" else "hanmeimei-desktop"),
        )
        if sys.platform in ("win32", "darwin") and os.getenv("HANMEIMEI_RUNTIME"):
            shutil.copytree(
                os.environ["HANMEIMEI_RUNTIME"],
                folder / "runtime",
                symlinks=sys.platform == "darwin",
            )
        out.parent.mkdir(parents=True, exist_ok=True)
        if out.suffix == ".zip":
            with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
                for path in folder.rglob("*"):
                    if path.is_file():
                        z.write(path, path.relative_to(tmp))
        else:
            with tarfile.open(out, "w:gz", compresslevel=4) as tar:
                tar.add(folder, arcname=folder.name)


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
