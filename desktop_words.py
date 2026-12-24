"""Offline pronunciation tables, optional ECDICT senses and user-triggered Edge speech."""

import asyncio
import gzip
import re
import shutil
import sys
from contextlib import closing
from functools import lru_cache
from pathlib import Path
import sqlite3
import english_dictionary as dictionary

ROOT = Path(__file__).resolve().parent
VOICES = {"us": "en-US-JennyNeural", "uk": "en-GB-SoniaNeural"}


@lru_cache(maxsize=2)
def ipa(name):
    with gzip.open(ROOT / "vendor/ipa" / name, "rt", encoding="utf8") as f:
        return dict(line.strip().split("\t", 1) for line in f if "\t" in line)


def lookup(word):
    word = word.lower()
    if not re.fullmatch(r"[a-z][a-z'-]{0,59}", word):
        raise ValueError("仅支持英文单词")
    data = dict(
        word=word,
        us=ipa("en.tsv.gz").get(word, ""),
        uk=ipa("en-GB.tsv.gz").get(word, ""),
        meaning="",
        phrases=[],
    )
    for file, table in [
        (dictionary.extended_database(), "stardict"),
        (dictionary.database(), "entries"),
    ]:
        if not file.is_file():
            continue
        with closing(sqlite3.connect(file.as_uri() + "?mode=ro", uri=True)) as db:
            row = db.execute(
                f"SELECT translation FROM {table} WHERE word=? COLLATE NOCASE", (word,)
            ).fetchone()
            if not row or not row[0]:
                continue
            data["meaning"] = row[0].replace(r"\n", "\n")
            for phrase, definition in db.execute(
                f"SELECT word,translation FROM {table} WHERE word LIKE ? AND translation != '' LIMIT 4",
                (word + " %",),
            ):
                data["phrases"].append(
                    [phrase, definition.replace(r"\n", "\n").splitlines()[0]]
                )
            break
    return data


def pronounce(host, word, accent):
    from desktop_model import shared_helper
    import subprocess
    import tempfile

    if accent not in VOICES or not re.fullmatch(r"[a-zA-Z][a-zA-Z'-]{0,59}", word):
        raise ValueError("请选择英文单词")
    with tempfile.TemporaryDirectory(dir=host.temp.name) as d:
        audio = Path(d) / "word.mp3"
        try:
            import edge_tts
        except ImportError:
            try:
                helper = shared_helper()
                python = (
                    helper
                    / ".edge-tts"
                    / (
                        "Scripts/python.exe"
                        if sys.platform == "win32"
                        else "bin/python"
                    )
                )
                result = subprocess.run(
                    [python, "-I", helper / "edge-tts.py", VOICES[accent][:5]],
                    input=word.encode(),
                    capture_output=True,
                    timeout=20,
                    check=True,
                )
                audio.write_bytes(result.stdout)
            except (RuntimeError, OSError) as exc:
                raise ValueError(
                    "未找到 Edge TTS，请安装 edge-tts 或启用浏览器共享助手"
                ) from exc
            except subprocess.SubprocessError as exc:
                raise ValueError("Edge TTS 暂时不可用，请检查网络后重试") from exc
        else:
            try:
                asyncio.run(
                    edge_tts.Communicate(
                        word, VOICES[accent], connect_timeout=6, receive_timeout=10
                    ).save(str(audio))
                )
            except Exception as exc:
                raise ValueError("Edge TTS 暂时不可用，请检查网络后重试") from exc
        host.check()
        if sys.platform == "darwin":
            host.run(["afplay", str(audio)])
        elif sys.platform == "win32":
            host.run(
                [
                    "powershell",
                    "-NoProfile",
                    "-Command",
                    "Add-Type -AssemblyName PresentationCore; $p=New-Object System.Windows.Media.MediaPlayer; $p.Open([Uri]$env:HMM_WORD); $p.Play(); Start-Sleep -Milliseconds 3500; $p.Close()",
                ],
                env={**__import__("os").environ, "HMM_WORD": str(audio)},
            )
        elif shutil.which("ffplay"):
            host.run(["ffplay", "-v", "error", "-nodisp", "-autoexit", str(audio)])
        elif shutil.which("mpv"):
            host.run(["mpv", "--no-video", str(audio)])
        else:
            raise ValueError("请安装 ffplay 或 mpv 播放单词发音")
        return dict(status="朗读完成")
