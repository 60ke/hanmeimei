#!/usr/bin/env python3
"""GPUI desktop host. Owns private pipes, worker lifetime and the original profile."""

import csv, io, json, os, subprocess, sys, tempfile, threading, time
from contextlib import suppress
from pathlib import Path
from PIL import Image
import translate as tr
import desktop_online
import desktop_preferences as prefs
from desktop_model import Model, shared_helper, MODEL, ROOT
from records import RecordStore
from languages import LANGUAGES, infer
from backup_tools import Backups, SECTIONS, atomic_write
from theme_presets import PRESETS
from translation_preferences import preprocess


def system_ocr(path, cfg):
    import shutil
    exe = shutil.which("tesseract", path=tr.ENV["PATH"])
    if not exe:
        raise ValueError("未安装文字识别引擎，请安装 Tesseract 及中英文语言包，或在设置中选择图片识别服务")
    env = tr.ENV if str(exe).startswith(str(tr.DEPS)) else os.environ
    available = subprocess.check_output([exe, "--list-langs"], text=True, env=env).splitlines()
    languages = [v for v in cfg.get("ocr_language", "chi_sim+eng").split("+") if v in available]
    if not languages:
        raise ValueError("未找到对应识别语言包，请安装 Tesseract 语言包或调整识别语言")
    return subprocess.check_output([exe, str(path), "stdout", "-l", "+".join(languages),
                                    "--psm", "6"], env=env, text=True, timeout=90).strip()


def worker():
    request = json.load(sys.stdin)
    if request["action"] == "ocr":
        path = Path(request["path"])
        cfg = tr.prefs()
        if sys.platform == "linux" and cfg.get("ocr_engine", "paddle") == "paddle":
            import paddle_recognize as paddle
            if not (paddle.ROOT / ".ocr-env/bin/python").is_file() or not paddle.DETECTOR.is_file():
                return system_ocr(path, cfg)
        return tr.recognize(path)
    return tr.translate(
        request["text"],
        request.get("source"),
        request.get("target"),
        engine_override=request.get("provider"),
    )


class Host:
    def __init__(self):
        self.store = RecordStore()
        self.backups = Backups(tr.CONFIG, self.store.path.parent)
        self.model = Model()
        self.keys = self.view = self.proc = self.platform = None
        self.lock = threading.RLock()
        self.busy = False
        self.cancelled = threading.Event()
        self.dictation = None
        self.closed = False
        self.temp = tempfile.TemporaryDirectory(prefix="hanmeimei-")
        self.image = None
        self.undo = []
        self.redo = []
        self.restore_path = None
        self.position_mode = "screen-center"

    def send(self, **ev):
        with self.lock:
            if self.view and self.view.poll() is None:
                with suppress(BrokenPipeError, OSError):
                    self.view.stdin.write(json.dumps(ev, ensure_ascii=False) + "\n")
                    self.view.stdin.flush()

    def present(self):
        with self.lock:
            if self.closed:
                return
            if self.view and self.view.poll() is None:
                self.send(activate=True)
                return
            binary = os.environ.get("HANMEIMEI_BIN")
            if not binary:
                suffix = ".exe" if os.name == "nt" else ""
                binary = next(
                    (
                        x / ("hanmeimei-desktop" + suffix)
                        for x in (
                            ROOT / "desktop",
                            ROOT / "desktop/target/release",
                            ROOT / "desktop/target/debug",
                        )
                        if (x / ("hanmeimei-desktop" + suffix)).is_file()
                    ),
                    None,
                )
            if not binary:
                raise RuntimeError("请在 desktop 构建 GPUI 二进制")
            p = self.view = subprocess.Popen(
                [binary]
                + (
                    ["--pin"]
                    if tr.prefs().get("gpui_pin", tr.prefs().get("pinned", False))
                    else []
                ),
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                text=True,
                encoding="utf8",
            )
            cfg = tr.prefs()
            from language_options import enabled_codes

            selected = enabled_codes(cfg)
            self.send(
                **prefs.presentation(),
                selection=cfg.get("selection_enabled", False),
                shortcuts=cfg.get("shortcuts_enabled", True),
                theme=cfg.get("ui_preset", "native"),
                engine=desktop_online.selected(cfg),
                target=cfg.get("gpui_target", "auto"),
                actions=list(tr.ACTIONS.items()),
                languages=sorted(
                    LANGUAGES,
                    key=lambda item: item[1] != "auto" and item[1] not in selected,
                ),
                busy=self.busy,
            )
            last = tr.CONFIG / "last-input.txt"
            if cfg.get("remember_source") and last.is_file():
                self.send(draft=last.read_text())
            threading.Thread(target=self.receive, args=(p,), daemon=True).start()

    def receive(self, p):
        for line in p.stdout:
            try:
                req = json.loads(line)
                if p is self.view:
                    self.request(req)
            except Exception as e:
                self.send(error=str(e)[:360])
        p.wait()
        if self.view is p:
            self.view = None
            if not self.platform or not self.platform.background:
                self.quit()

    def quit(self):
        self.closed = True
        self.cancel()
        self.send(exit=True)
        if self.platform:
            self.platform.stop()

    def cancel(self):
        self.cancelled.set()
        self.model.stop()
        with self.lock:
            if self.proc and self.proc.poll() is None:
                self.proc.kill()

    def check(self):
        if self.cancelled.is_set():
            raise InterruptedError("已取消")

    def run(self, cmd, data="", timeout=180, env=None):
        with self.lock:
            self.check()
            p = self.proc = subprocess.Popen(
                cmd,
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                env=env,
            )
        try:
            try:
                out, err = p.communicate(data.encode(), timeout=timeout)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()
                raise ValueError("操作超时")
            self.check()
            if p.returncode:
                raise ValueError(
                    err.decode(errors="replace").strip().split("\n")[-1][:250]
                    or "操作未完成"
                )
            return out.decode(errors="replace").strip()
        finally:
            with self.lock:
                self.proc = None

    def start(self, task, status):
        with self.lock:
            if self.busy:
                self.send(status="请先完成或取消当前任务")
                return
            self.busy = True
            self.cancelled.clear()
            self.send(busy=True, status=status)

        def run():
            try:
                event = task() or {}
                self.check()
            except (Exception, SystemExit) as e:
                event = {"error": "已取消" if self.cancelled.is_set() else str(e)[:320]}
            with self.lock:
                self.busy = False
                if (
                    self.view is None
                    and self.platform
                    and self.platform.background
                    and not self.closed
                ):
                    self.present()
                self.send(**event, done=True)

        threading.Thread(target=run, daemon=True).start()

    def request(self, r):
        a = r["action"]
        key = r.get("value", "")
        text = r.get("text", "")
        if a == "quit":
            self.quit()
        elif a in ("place", "remember"):
            from desktop_position import request

            if a == "place":
                self.position_mode = (
                    tr.prefs().get("selection_position", "cursor")
                    if key == "selection"
                    else tr.prefs().get("input_position", "screen-center")
                )
                request(self.view, self.position_mode)
            elif self.position_mode == "remember-last":
                request(self.view, self.position_mode, remember=True)
        elif a == "wordimage":
            data = self.store.image(int(key))
            if data:
                path = Path(self.temp.name) / f"{time.time_ns()}.png"
                path.write_bytes(data)
                self.send(**self.preview(path))
        elif a == "edit":
            self.start(
                lambda: self.edit(
                    r["mode"], r["points"], r.get("label", ""), r.get("stroke", [])
                ),
                "正在处理…",
            )
        elif a == "redo" and self.redo:
            self.undo.append(self.image)
            self.send(**self.preview(self.redo.pop(), False))
        elif a == "picture" and self.image:
            self.start(lambda: self.picture(key), "正在处理图片…")
        elif a == "undo":
            if self.undo:
                self.redo.append(self.image)
                self.send(**self.preview(self.undo.pop(), False))
            else:
                self.send(status="已回到原图")
        elif a == "imageocr" and self.image:
            self.start(lambda: self.file("image", [self.image]), "正在识别…")
        elif a == "cancel":
            self.cancel()
        elif a == "sendword":
            self.export_word = (text, r["result"])
            self.send(**prefs.sections(self, "sendword"))
        elif a == "panel":
            self.send(**prefs.sections(self, key))
        elif a == "change":
            if r["cmd"] == "restore":
                if not self.restore_path:
                    raise ValueError("请重新选择备份")
                self.backups.snapshot(SECTIONS)
                self.backups.restore(self.restore_path, SECTIONS)
                self.restore_path = None
                self.send(
                    **prefs.sections(self, "backup"),
                    status="已恢复，请重启以重新载入所有配置",
                )
            else:
                prefs.change(self, r["panel"], r["cmd"], r["fields"])
        elif a == "selection" or a == "shortcuts":
            name = "selection_enabled" if a == "selection" else "shortcuts_enabled"
            enabled = not tr.prefs().get(name, a == "shortcuts")
            if self.platform:
                self.platform.toggle(a, enabled)
            prefs.save(**{name: enabled})
            self.send(**{a: enabled})
        elif a == "theme" and key in PRESETS:
            prefs.save(ui_preset=key, ui_theme="dark" if key == "focus" else "light")
        elif a == "engine" and key in desktop_online.ENGINES:
            prefs.save(gpui_engine=key)
        elif a == "target":
            prefs.save(gpui_target=key)
        elif a == "records":
            book = key == "book"
            page = max(0, int(r.get("page", 0)))
            if isinstance(r.get("delete"), int):
                self.store.remove(book, r["delete"])
            rows = self.store.rows(book, query=r.get("query", ""))
            page = min(page, max(0, (len(rows) - 1) // 20))
            entries = rows[20 * page : 20 * page + 20]
            self.send(
                image_ids=[v[0] for v in entries if v[1] in ("screenshot", "pin")],
                section=key,
                page=page,
                more=len(rows) > 20 * (page + 1),
                records=[v[2:] for v in entries],
                ids=[v[0] for v in entries],
            )
        elif a == "save":
            self.store.add(text, r["result"], vocabulary=True)
            self.send(status="已加入生词本")
        elif a == "model":
            try:
                path = shared_helper() / "hy" / MODEL
                self.send(
                    model="已找到共享文件，加载时校验" if path.exists() else "尚未下载",
                    location=str(path),
                )
            except RuntimeError as e:
                self.send(model=str(e), location="")
        elif a == "prepare":
            self.start(self.prepare, "检查 Chrome 共享模型…")
        elif a == "translate":
            self.start(lambda: self.translate(text, r), "翻译中…")
        elif a == "speak":
            self.start(lambda: self.speak(text), "朗读中…")
        elif a == "file":
            self.start(
                lambda: self.file(key, [Path(p) for p in r["paths"]]), "正在处理文件…"
            )
        elif a == "dictate":
            if self.dictation:
                self.dictation.set()
                self.send(recording=False, status="正在识别语音…")
            elif not self.busy:
                from desktop_tools import perform
                self.dictation = threading.Event()

                def record():
                    try:
                        self.send(recording=True)
                        return perform(self, "voice", self.dictation, inline=True)
                    finally:
                        self.dictation = None

                self.start(record, "正在录音，再次点击麦克风结束")
        elif a == "tool":
            self.tool(key)

    def prepare(self):
        msg = self.model.ask({"action": "prepare"}, self.send)
        return dict(
            status=msg["status"],
            model=msg["status"],
            location=str(shared_helper() / "hy" / MODEL),
        )

    def translate(self, text, r=None):
        if not text.strip():
            raise ValueError("请输入原文")
        cfg = tr.prefs()
        r = r or {}
        target = r.get("target", cfg.get("gpui_target", "auto"))
        source = r.get("source", "auto")
        engine = r.get("engine", desktop_online.selected(cfg))
        kind = r.get("kind", "input-translation")
        additional = []
        alternate = cfg.get("secondary_target")
        if (
            target == cfg.get("target")
            and (source if source != "auto" else infer(text)) == target
            and alternate
            and alternate != "auto"
        ):
            target = alternate
        if engine in ("hy", "microsoft", "google"):
            if source == "auto" and (engine == "hy" or target == "auto"):
                source = infer(text)
            if target == "auto":
                target = "en" if source.startswith("zh") else "zh-CN"
            if engine == "hy" and target not in ("en", "zh-CN"):
                raise ValueError("混元仅支持中英文目标，请切换服务")
            content = preprocess(text, cfg)
            from glossary_terms import matching

            terms = (
                matching(tr.CONFIG, source, target)
                if cfg.get("glossary_enabled", True)
                else {}
            )
            stream = r.get("action") == "translate"
            if engine == "hy":
                value = self.model.translate(
                    content, target, self.send, terms=terms, check=self.check, stream=stream,
                )
            else:
                value = desktop_online.translate(
                    engine, content, r.get("source", "auto"), target, cfg, terms,
                    self.check, self.send if stream else None,
                )
        else:
            from service_order import choices, enabled

            chosen = cfg.get("engine", "local")
            providers = (
                enabled(tr.CONFIG, "translation") if chosen == "ordered" else [chosen]
            )
            names = {key: title for title, key in choices(tr.CONFIG, "translation")}
            visible = [
                k
                for k in providers
                if k not in cfg.get("translation_hidden_services", [])
            ]
            if not visible:
                raise ValueError("请至少启用并显示一个翻译服务")
            value = None
            errors = []
            for provider in visible:
                self.check()
                try:
                    result = self.run(
                        [sys.executable, __file__, "--worker"],
                        json.dumps(
                            dict(
                                action="translate",
                                text=text,
                                source=source,
                                target=target,
                                provider=provider,
                            )
                        ),
                        300,
                    )
                    if not result:
                        raise ValueError("服务未返回译文")
                    if value is None:
                        value = result
                    else:
                        additional.append((names.get(provider, provider), result))
                except ValueError as exc:
                    errors.append((names.get(provider, provider), str(exc)))
            if not value:
                raise ValueError(" / ".join(m for _, m in errors))
            additional.extend(errors)
        self.check()
        if not value.strip():
            raise ValueError("翻译结果为空")
        self.store.add(text, value, kind)
        if cfg.get("remember_source"):
            atomic_write(tr.CONFIG / "last-input.txt", text.encode())
        event = dict(
            original=text,
            result=value,
            status="翻译完成",
            additional=additional,
            markdown=cfg.get("render_markdown", False),
        )
        mode = cfg.get(
            "copy_result_mode", "translated" if cfg.get("auto_copy") else "off"
        )
        copied = {"original": text, "translated": value, "both": text + "\n" + value}
        if cfg.get("show_preprocessed"):
            event["processed"] = preprocess(text, cfg)
        if mode in copied:
            event["clipboard"] = copied[mode]
            if cfg.get("notify_auto_copy") and sys.platform == "linux":
                with suppress(OSError):
                    subprocess.Popen(
                        ["notify-send", "韩梅梅", "已复制翻译结果"],
                        stderr=subprocess.DEVNULL,
                    )
        return event

    def speak(self, text):
        if sys.platform == "darwin":
            self.run(["say"], text)
        elif os.name == "nt":
            self.run(
                [
                    "powershell",
                    "-NoProfile",
                    "-Command",
                    "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak([Console]::In.ReadToEnd())",
                ],
                text,
            )
        else:
            self.run([sys.executable, ROOT / "speech_service.py", "--speak"], text)
        return dict(status="朗读完成")

    def ocr(self, path):
        text = self.run(
            [sys.executable, __file__, "--worker"],
            json.dumps(dict(action="ocr", path=str(path))),
        )
        if not text:
            raise ValueError("未识别到文字")
        self.store.add("", text, "ocr")
        return text

    def file(self, key, paths):
        if not paths:
            return dict(status="已取消")
        path = paths[0]
        if key == "editor":
            dest = Path(self.temp.name) / f"{time.time_ns()}.png"
            with Image.open(path) as image:
                image.convert("RGBA").save(dest)
            return self.preview(dest)
        if key == "image":
            return dict(input=self.ocr(path), kind="screenshot-translation")
        if key == "document":
            if path.suffix.lower() == ".pdf":
                text = self.run(["pdftotext", "-layout", path, "-"])
            else:
                if path.stat().st_size > 2**20:
                    raise ValueError("文档超过 1 MiB，请分段导入")
                text = path.read_text("utf-8-sig")
            return dict(input=text, kind="input-translation")
        if key == "install":
            prefs.PluginCatalog().install(path)
            return prefs.sections(self, "plugins") | dict(status="插件已安装")
        if key == "restore":
            self.backups.read(path, SECTIONS)
            self.restore_path = path
            return dict(
                panel="restore",
                note="将用所选备份恢复配置和数据库。操作前自动创建本地快照。",
                buttons=[prefs.link("恢复所选备份", "confirm:restore")],
                fields=[],
                submit="",
            )
        if key in ("terms", "bookin"):
            with path.open(encoding="utf-8-sig", newline="") as fp:
                rows = list(csv.reader(fp))
            if key == "terms":
                prefs.write_terms(prefs.read_rows(rows) | prefs.load(tr.CONFIG))
            else:
                if rows and rows[0] == ["原文", "译文"]:
                    rows = rows[1:]
                if any(len(row) != 2 for row in rows):
                    raise ValueError("每行须包含原文、译文两列")
                for src, dst in rows:
                    self.store.add(src, dst, vocabulary=True)
            return prefs.sections(
                self, "glossary" if key == "terms" else "backup"
            ) | dict(status="导入完成")
        if key in ("termsout", "bookout"):
            data = io.StringIO()
            writer = csv.writer(data)
            if key == "termsout":
                writer.writerow(prefs.HEADER)
                writer.writerows(prefs.serialize(prefs.load(tr.CONFIG)))
            else:
                writer.writerow(["原文", "译文"])
                writer.writerows(row[2:4] for row in self.store.rows(True))
            atomic_write(path, data.getvalue().encode("utf-8-sig"))
            return dict(status="已导出")
        if key == "saveimage" and self.image:
            from desktop_export import export

            return export(self.image, path)
            return dict(status="图片已保存")
        if key == "stitch":
            if len(paths) < 2:
                raise ValueError("请选择至少两张有重叠区域的截图")
            dest = Path(self.temp.name) / f"{time.time_ns()}.png"
            from scroll_mosaic import ScrollMosaic

            with Image.open(paths[0]) as first:
                mosaic = ScrollMosaic(first)
            for file in paths[1:]:
                with Image.open(file) as frame:
                    mosaic.add(frame)
            mosaic.image.save(dest)
            return self.preview(dest)
        raise ValueError("未知文件操作")

    def preview(self, path, fresh=True):
        if fresh:
            self.source_picture = path
            self.translated_picture = None
            self.undo.clear()
            self.redo.clear()
        self.image = path
        with Image.open(path) as frame:
            dimensions = frame.size
        return dict(
            image=str(path),
            dimensions=dimensions,
            fresh=fresh,
            status="拖动鼠标选择区域 · 原文件保持不变",
        )

    def picture(self, key):
        if key in ("quick", "copy"):
            from desktop_export import export

            if key == "quick" and not tr.prefs().get("imageExport", {}).get(
                "quickSave"
            ):
                return dict(invoke="panel:file:saveimage")
            return export(
                self.image,
                Path(self.temp.name) / "clipboard.png" if key == "copy" else None,
                clipboard=key == "copy",
            )
        if key in ("source", "translated"):
            path = self.source_picture if key == "source" else self.translated_picture
            if not path:
                raise ValueError("请先执行原图翻译")
            if path != self.image:
                self.undo.append(self.image)
                self.redo.clear()
            return self.preview(path, False)
        if key == "layer":
            return dict(layer=self.ocr(self.image), status="再次点击文字层可收起")

        if key == "ocr":
            return dict(draft=self.ocr(self.image), status="识别完成")
        if key == "barcode":
            if sys.platform == "linux":
                text = self.run(["ZXingReader", "-bytes", self.image], env=tr.ENV)
            else:
                import zxingcpp

                text = "\n".join(
                    code.text for code in zxingcpp.read_barcodes(Image.open(self.image))
                )
            return dict(draft=text, status="识别完成")
        if key == "overlay":
            dest = Path(self.temp.name) / f"{time.time_ns()}.png"
            tr.overlay(self.image, dest, lambda s: self.translate(s)["result"])
            self.translated_picture = dest
            self.undo.append(self.image)
            self.redo.clear()
            return self.preview(dest, False)
        if key == "vision":
            return prefs.sections(self, "vision")
        raise ValueError("未知图片操作")

    def edit(self, mode, points, label="", stroke=()):
        from PIL import ImageDraw
        import math

        with Image.open(self.image) as frame:
            image = frame.convert("RGBA")
        (x, y), (a, b) = [
            (max(0, min(image.width, round(u))), max(0, min(image.height, round(v))))
            for u, v in points
        ]
        box = (min(x, a), min(y, b), max(x, a), max(y, b))
        if mode not in ("line", "arrow", "pen", "text", "number") and (
            box[2] - box[0] < 2 or box[3] - box[1] < 2
        ):
            raise ValueError("选区太小")
        pen = ImageDraw.Draw(image)
        width = max(3, min(image.size) // 200)
        style = tr.prefs().get("annotationStyle", {})
        width = max(1, min(48, int(style.get("strokeWidth", width))))
        block = max(2, min(128, int(style.get("mosaicBlockSize", 16))))
        red = style.get("annotationColor", "#ed3d37")
        fill = style.get("fillColor", red) if style.get("fillEnabled") else None
        if mode == "scroll":
            from desktop_tools import scroll_capture

            return scroll_capture(self, box, image.size)
        if mode == "crop":
            image = image.crop(box)
        elif mode == "box":
            pen.rectangle(box, outline=red, width=width, fill=fill)
        elif mode == "circle":
            pen.ellipse(box, outline=red, width=width, fill=fill)
        elif mode == "redact":
            pen.rectangle(box, fill="black")
        elif mode == "blur":
            area = image.crop(box)
            mask = area.resize(
                (max(1, area.width // block), max(1, area.height // block))
            ).resize(area.size, Image.Resampling.NEAREST)
            image.paste(mask, box)
        elif mode == "line":
            pen.line((x, y, a, b), fill=red, width=width)
        elif mode == "pen":
            pen.line(
                [(x, y), *map(tuple, stroke), (a, b)],
                fill=red,
                width=width,
                joint="curve",
            )
        elif mode == "highlight":
            shade = Image.new("RGBA", image.size)
            ImageDraw.Draw(shade).rectangle(box, fill=(255, 207, 0, 100))
            image = Image.alpha_composite(image, shade)
        elif mode in ("text", "number"):
            from PIL import ImageFont

            from desktop_fonts import font_path

            size = min(120, max(18, abs(b - y)))
            size = max(8, min(240, int(style.get("fontSize", size))))
            font = (
                ImageFont.load_default(size=size)
                if mode == "number"
                else ImageFont.truetype(font_path(), size)
            )
            if mode == "number":
                pen.ellipse((x - size, y - size, x + size, y + size), fill=red)
                pen.text(
                    (x, y),
                    str(len(self.undo) + 1),
                    font=font,
                    fill="white",
                    anchor="mm",
                )
            else:
                if not label.strip():
                    raise ValueError("请先填写标注文字")
                pen.text((x, y), label[:256], font=font, fill=red, anchor="lt")
        elif mode == "arrow":
            angle = math.atan2(b - y, a - x)
            pen.line((x, y, a, b), fill=red, width=width)
            pen.polygon(
                [(a, b)]
                + [
                    (a - width * 6 * math.cos(t), b - width * 6 * math.sin(t))
                    for t in (angle - 0.5, angle + 0.5)
                ],
                fill=red,
            )
        else:
            raise ValueError("请选择编辑工具")
        dest = Path(self.temp.name) / f"{time.time_ns()}.png"
        image.save(dest)
        self.redo.clear()
        self.undo.append(self.image)
        if len(self.undo) > 20:
            self.undo.pop(0)
        return self.preview(dest, False)

    def tool(self, key):
        if key not in tr.ACTIONS and key != "scroll":
            raise ValueError("未知操作")
        if key == "local":
            self.present()
            return
        if key in ("preferences", "history", "glossary"):
            self.present()
            if key == "glossary":
                self.send(**prefs.sections(self, "glossary"))
            else:
                self.send(navigate="settings" if key == "preferences" else "history")
            return
        if key in ("document", "stitch", "paste"):
            self.present()
            self.send(invoke="tool:" + key)
            return
        def execute():
            try:
                return self.perform(key)
            finally:
                if key in ("shot", "ocr", "shot-copy", "ocr-copy"):
                    self.present()
        self.start(execute, "请选择截图区域" if key in ("shot", "ocr") else "正在处理…")

    def perform(self, key):
        from desktop_tools import perform

        return perform(self, key)


if __name__ == "__main__":
    if "--self-test" in sys.argv:
        binary = os.environ.get("HANMEIMEI_BIN") or ROOT / "desktop/hanmeimei-desktop"
        subprocess.run([binary, "--self-test"], check=True)
    elif "--worker" in sys.argv:
        try:
            print(worker())
        except Exception as exc:
            print(str(exc), file=sys.stderr)
            sys.exit(1)
    else:
        from desktop_platform import run

        run(Host())
