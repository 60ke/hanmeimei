"""Screenshot, selection and dictation operations for the GPUI host."""

import time, sys, os, shutil, subprocess
from pathlib import Path
from PIL import Image
import translate as tr


def capture(host):
    path = Path(host.temp.name) / f"{time.time_ns()}.png"
    time.sleep(0.28)
    if sys.platform == "darwin":
        host.run(["screencapture", "-i", "-x", path])
    elif sys.platform == "win32":
        from desktop_portable import win_capture

        win_capture(path)
    else:
        if shutil.which("spectacle"):
            host.run(["spectacle", "-i", "-b", "-n", "-r", "-o", path])
        elif shutil.which("gnome-screenshot"):
            host.run(["gnome-screenshot", "-a", "-f", path])
        else:
            raise ValueError("请安装 KDE Spectacle 或 gnome-screenshot，或选择图片翻译")
        # Some compositors finish writing after the capture command exits.
        for _ in range(25):
            host.check()
            if path.is_file() and path.stat().st_size:
                break
            time.sleep(0.06)
    if not path.is_file():
        raise ValueError("已取消截图")
    host.store.add_image(path, "screenshot")
    if tr.prefs().get("save_captures"):
        folder = tr.DATA / "captures"
        folder.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, folder / path.name)
    return path


def selected():
    if sys.platform == "linux":
        if os.getenv("WAYLAND_DISPLAY"):
            return tr.selected()
        return subprocess.check_output(["xsel", "-op"], text=True, timeout=4)
    import pyperclip
    from pynput.keyboard import Controller, Key

    kb = Controller()
    old = pyperclip.paste()
    with kb.pressed(Key.cmd if sys.platform == "darwin" else Key.ctrl):
        kb.tap("c")
    for _ in range(20):
        time.sleep(0.04)
        text = pyperclip.paste()
        if text and text != old:
            return text
    raise ValueError("未检测到新的选区，请复制文字后粘贴翻译")


def perform(host, key, stop=None, *, inline=False):
    if key == "copy-selection":
        return dict(clipboard=selected(), status="已复制原文")
    if key == "scroll":
        time.sleep(0.4)
        path = Path(host.temp.name) / f"screen-{time.time_ns()}.png"
        screen_frame(host).save(path)
        return host.preview(path) | dict(
            scroll=True,
            status="框选滚动区域，窗口收起后请缓慢滚动 · 停止约 3 秒后自动完成",
        )
    cfg = tr.prefs()
    if key in ("field", "replace", "local-selection", "translate-copy", "speak"):
        field = None
        if key in ("field", "replace") and sys.platform == "linux":
            from focused_edit import focused_field

            focus = tr.active_window()
            field = focused_field(key == "field", focus)
        text = field[1] if field else selected()
        if key == "speak":
            return host.speak(text)
        if key == "local-selection":
            host.present()
            return dict(input=text, kind="selection-translation")
        ev = host.translate(text, dict(kind="selection-translation"))
        if (
            field
            and tr.active_window() == focus
            and focused_field(key == "field", focus) == field
            and field[0].set_text_contents(ev["result"])
        ):
            ev["status"] = "已替换"
            return ev
        host.present()
        ev.update(
            clipboard=ev["result"],
            draft=text,
            status="已复制译文"
            if key == "translate-copy"
            else "无法安全替换，已复制译文",
        )
        return ev
    if key == "voice":
        from voice_options import capture_target, process_text

        target = capture_target(cfg) if sys.platform == "linux" and not inline else None
        audio = Path(host.temp.name) / f"speech-{time.time_ns()}.wav"
        seconds = max(1, min(60, int(cfg.get("seconds", 6)))) if stop is None else 120
        host.send(status=f"正在录音 · 最长 {seconds} 秒")
        if sys.platform == "linux":
            import signal

            args = [
                "pw-record",
                "--rate",
                "16000",
                "--channels",
                "1",
                "--format",
                "s16",
            ]
            if cfg.get("microphone"):
                args += ["--target", cfg["microphone"]]
            host.check()
            with subprocess.Popen([*args, audio], stderr=subprocess.PIPE) as recorder:
                try:
                    deadline = time.monotonic() + seconds
                    while recorder.poll() is None:
                        host.check()
                        if time.monotonic() >= deadline or (
                            stop is not None and stop.is_set()
                        ):
                            recorder.send_signal(signal.SIGINT)
                            break
                        time.sleep(0.04)
                    _, err = recorder.communicate(timeout=3)
                finally:
                    if recorder.poll() is None:
                        recorder.kill()
                if not audio.exists() or audio.stat().st_size <= 44:
                    raise ValueError(
                        err.decode(errors="replace")[-180:] or "录音过短或麦克风不可用"
                    )
        else:
            import sounddevice as sd, wave

            with wave.open(str(audio), "wb") as wav:
                wav.setparams((1, 2, 16000, 0, "NONE", "not compressed"))
                with sd.RawInputStream(
                    samplerate=16000, channels=1, dtype="int16"
                ) as stream:
                    for _ in range(seconds * 10):
                        host.check()
                        if stop is not None and stop.is_set():
                            break
                        wav.writeframesraw(bytes(stream.read(1600)[0]))
        host.send(status="正在识别语音…", recording=False)
        model = cfg.get("whisper_path", str(tr.MODELS / "ggml-tiny.bin"))
        if sys.platform == "linux" and (
            cfg.get("asr_model") or not cfg.get("whisper_path")
        ):
            import asr_models

            text = asr_models.recognize(
                cfg.get("asr_model", "whisper-tiny"),
                audio,
                cfg.get("voice_language", "auto"),
            )
        else:
            text = host.run(
                ["whisper-cli", "-m", model, "-f", audio, "-l", "auto", "-nt", "-np"],
                env=tr.ENV if sys.platform == "linux" else None,
            )
        if not text:
            raise ValueError("未识别到语音")
        host.check()

        text = process_text(text, cfg)
        host.check()
        host.store.add("", text, "voice")
        if inline:
            return dict(draft=text, status="语音识别完成")
        output = cfg.get("voice_output", "preview")
        if target and output == "paste" and target == capture_target(cfg):
            node = target[1]
            if not node.get_n_selections() and node.insert_text(
                target[2], text, len(text)
            ):
                return dict(status="已写入原输入框")
        host.present()
        if output in ("copy", "paste"):
            return dict(
                draft=text,
                clipboard=text,
                status="已复制" if output == "copy" else "无法安全写入，已复制",
            )

        return dict(draft=text, status="语音识别完成")
    path = capture(host)
    if key == "capture-copy":
        if sys.platform == "linux":
            subprocess.run(
                ["wl-copy", "--type", "image/png"], input=path.read_bytes(), check=True
            )
            return dict(status="截图已复制")
        host.present()
        return host.preview(path) | dict(copyimage=True)
    if key != "shot":
        host.present()
    if key in ("capture", "pin"):
        if key == "pin":
            host.store.add_image(path, "pin")
        return host.preview(path) | dict(pin=key == "pin")
    if key == "overlay":
        dest = path.with_name("translated-" + path.name)
        tr.overlay(path, dest, lambda s: host.translate(s)["result"])
        host.preview(path)
        host.translated_picture = dest
        return host.preview(dest, False)
    if key == "barcode":
        if sys.platform == "linux":
            text = host.run(["ZXingReader", "-bytes", path], env=tr.ENV)
        else:
            import zxingcpp

            text = "\n".join(
                code.text for code in zxingcpp.read_barcodes(Image.open(path))
            )
        return dict(draft=text, status="识别完成")
    from desktop_position import pointer
    cursor=pointer() if key=="shot" else None
    host.send(status="正在识别截图文字…")
    text = host.ocr(path)
    if key in ("ocr", "ocr-copy"):
        event = (
            dict(draft=text, status="识别完成", ocr=True)
            if cfg.get("ocr_panel", True)
            else dict(status="识别结果已保存到历史")
        )
        if key == "ocr-copy" or cfg.get("ocr_auto_copy"):
            event["clipboard"] = text
        return event
    if key == "shot-copy":
        ev = host.translate(text, dict(kind="screenshot-translation"))
        return ev | dict(draft=text, clipboard=ev["result"], status="译文已复制")
    return dict(input=text, kind="screenshot-translation", floating=True,cursor=cursor)


def screen_frame(host):
    if sys.platform != "linux":
        from PIL import ImageGrab

        return ImageGrab.grab(all_screens=True).convert("RGB")
    path = Path(host.temp.name) / f"frame-{time.time_ns()}.png"
    try:
        host.run(["spectacle", "-b", "-n", "-f", "-o", path], timeout=15)
        with Image.open(path) as frame:
            return frame.convert("RGB")
    finally:
        path.unlink(missing_ok=True)


def scroll_capture(host, box, size):
    from scroll_mosaic import ScrollMosaic

    if min(box[2] - box[0], box[3] - box[1]) < 32:
        raise ValueError("滚动选区至少需要 32 × 32 像素")
    time.sleep(0.45)
    started = last = time.monotonic()
    mosaic = None
    changed = False
    while time.monotonic() - started < 45:
        host.check()
        screen = screen_frame(host)
        if screen.size != size:
            raise ValueError("屏幕布局已改变，请重新框选")
        frame = screen.crop(box)
        if mosaic is None:
            mosaic = ScrollMosaic(frame)
        else:
            before = mosaic.image.size
            try:
                mosaic.add(frame)
            except ValueError as exc:
                if "唯一重叠" not in str(exc):
                    raise
            if mosaic.image.size != before:
                changed = True
                last = time.monotonic()
        if time.monotonic() - last > (2.5 if changed else 7):
            break
        time.sleep(0.28)
    if not changed:
        raise ValueError("未检测到可拼接的滚动，请避开固定栏并缓慢滚动")
    path = Path(host.temp.name) / f"scroll-{time.time_ns()}.png"
    mosaic.image.save(path)
    host.store.add_image(path, "screenshot")
    return host.preview(path)
