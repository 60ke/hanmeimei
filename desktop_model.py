"""Private, persistent translation worker using the browser helper's verified model."""

import json, os, re, shlex, shutil, subprocess, sys, threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent
MODEL = "Hy-MT2-1.8B-Q4_K_M.gguf"


def manifests():
    name = "local.duidu.chat"
    if sys.platform == "win32":
        import winreg

        for vendor in ("Google\\Chrome", "Microsoft\\Edge", "Chromium"):
            try:
                yield Path(
                    winreg.QueryValue(
                        winreg.HKEY_CURRENT_USER,
                        "Software\\" + vendor + "\\NativeMessagingHosts\\" + name,
                    )
                )
            except OSError:
                pass
    else:
        mac = sys.platform == "darwin"
        base = Path.home() / ("Library/Application Support" if mac else ".config")
        for browser in (
            ("Google/Chrome", "Chromium", "Microsoft Edge")
            if mac
            else ("google-chrome", "chromium", "microsoft-edge")
        ):
            yield base / browser / "NativeMessagingHosts" / (name + ".json")


def shared_helper():
    explicit = os.getenv("HANMEIMEI_HELPER")
    if explicit:
        roots = [Path(explicit)]
    else:
        roots = []
        for file in manifests():
            try:
                info = json.loads(file.read_text("utf8"))
                path = Path(info["path"])
                if info["name"] == "local.duidu.chat" and path.is_absolute():
                    roots.append(path.parent)
            except (OSError, ValueError, KeyError, TypeError):
                pass
    for root in roots:
        if (root / "hy/engine.mjs").is_file():
            return root.resolve()
    raise RuntimeError("未找到 Chrome 本地助手，请安装助手或设置 HANMEIMEI_HELPER")


class Model:
    def __init__(self):
        self.proc = None
        self.lock = threading.Lock()
        self.timer = None

    def stop(self):
        with self.lock:
            if self.timer:
                self.timer.cancel()
            p, self.proc = self.proc, None
            if p:
                if p.poll() is None:
                    p.kill()
                p.wait()

    def ask(self, request, notify):
        with self.lock:
            if self.timer:
                self.timer.cancel()
            if not self.proc or self.proc.poll() is not None:
                root = shared_helper()
                node = shutil.which("node")
                if (root / "run.sh").is_file():
                    args = shlex.split((root / "run.sh").read_text(), comments=True)
                    if (
                        len(args) > 1
                        and args[0] == "exec"
                        and Path(args[1]).name == "node"
                        and Path(args[1]).is_file()
                    ):
                        node = args[1]
                if not node:
                    raise RuntimeError("请安装 Node.js")
                self.proc = subprocess.Popen(
                    [node, ROOT / "desktop/hy-worker.mjs", root],
                    stdin=subprocess.PIPE,
                    stdout=subprocess.PIPE,
                    text=True,
                    encoding="utf8",
                )
            proc = self.proc
        try:
            proc.stdin.write(json.dumps(request) + "\n")
            proc.stdin.flush()
            for line in proc.stdout:
                msg = json.loads(line)
                if "error" in msg:
                    self.stop()
                    raise ValueError(msg["error"])
                if msg.get("done"):
                    return msg
                notify(**msg)
            raise RuntimeError("本地推理已停止")
        finally:
            with self.lock:
                if proc is self.proc:
                    self.timer = threading.Timer(300, self.stop)
                    self.timer.daemon = True
                    self.timer.start()

    def translate(self, text, target, notify, *, terms=None, check=None, stream=True):
        parts = list(segments(text, terms or {}))
        total = sum(infer for _, infer in parts)
        out = []
        sent = completed = 0
        for part, infer in parts:
            if check:
                check()
            if not infer:
                out.append(part)
                continue
            value = self.ask(
                dict(action="translate", text=part.strip(), target=target), notify
            )["result"]
            if check:
                check()
            out.append(
                part[: len(part) - len(part.lstrip())]
                + value
                + part[len(part.rstrip()) :]
            )
            completed += 1
            # The final result is delivered atomically with history and clipboard data.
            if stream and completed < total:
                notify(delta="".join(out[sent:]), completed=completed, total=total)
                sent = len(out)
        return "".join(out)


# Bound first-result latency even for prose without newlines. At most 960 UTF-16
# units per request, below the helper's 2200-unit limit even for astral characters.
_BOUNDARY = re.compile(r"[。！？；]|[.!?;](?=\s|$)")


def segments(text, terms, limit=480):
    """Yield (text, needs_inference), preserving spacing and glossary replacements."""
    if terms:
        pattern = "(" + "|".join(map(re.escape, sorted(terms, key=len, reverse=True))) + ")"
        pieces = re.split(pattern, text)
    else:
        pieces = [text]
    for i, piece in enumerate(pieces):
        if i % 2:
            yield terms[piece], False
            continue
        for line in piece.splitlines(keepends=True):
            start = 0
            while len(line) - start > limit:
                window = line[start:start + limit]
                stop = max((m.end() for m in _BOUNDARY.finditer(window + line[start + limit])
                            if m.end() <= limit), default=0)
                if not stop:
                    stop = max((m.end() for m in re.finditer(r"\s+", window)), default=limit)
                part = line[start:start + stop]
                yield part, bool(part.strip())
                start += stop
            part = line[start:]
            yield part, bool(part.strip())
