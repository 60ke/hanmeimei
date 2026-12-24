"""Run real GPUI commands in a temporary profile without importing Qt."""

import sys, os, tempfile, time, json
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.modules["PyQt6"] = None
profile = tempfile.TemporaryDirectory()
root = Path(profile.name)
os.environ.update(
    XDG_CONFIG_HOME=str(root / "config"), XDG_DATA_HOME=str(root / "data")
)
from desktop_host import Host
import desktop_preferences as prefs
import translate
from desktop_model import shared_helper, MODEL

host = Host()
events = []
host.send = lambda **ev: events.append(ev)


def call(**r):
    events.clear()
    host.request(r)
    end = time.monotonic() + 90
    while host.busy and time.monotonic() < end:
        time.sleep(0.05)
    assert not host.busy and events and not events[-1].get("error"), events
    return events[-1]


for section in [
    "advanced",
    "visible",
    "detector",
    "pair",
    "typography",
    "selectionbar",
    "effects",
    "placement",
    "trayclick",
    "locale",
    "toolbar",
    "appearance",
    "wordbooks",
    "anki",
    "eudic",
    "webdav",
    "sendword",
    "languages",
    "general",
    "translation",
    "ocr",
    "speech",
    "order:translation",
    "order:ocr",
    "order:speech",
    "plugins",
    "glossary",
    "term",
    "retention",
    "voice",
    "voiceout",
    "new:translation",
    "new:ocr",
    "new:speech",
    "create:translation:openai",
    "network",
    "ocrlang",
    "keys",
    "backup",
    "sync",
    "remote:gist",
]:
    assert call(action="panel", value=section)["panel"] == section
print("settings pages OK")
fields = dict(
    name="Local API",
    endpoint="http://127.0.0.1:1234/v1",
    model="demo",
    token="test-only",
    options="{}",
)
from http.server import BaseHTTPRequestHandler, HTTPServer
from threading import Thread


class MockTranslation(BaseHTTPRequestHandler):
    def do_POST(self):
        self.server.auth = self.headers.get("Authorization")
        self.rfile.read(int(self.headers["Content-Length"]))
        self.send_response(200)
        self.end_headers()
        self.wfile.write(
            json.dumps({"choices": [{"message": {"content": "ok"}}]}).encode()
        )

    def log_message(self, *args):
        pass


with HTTPServer(("127.0.0.1", 0), MockTranslation) as service:
    Thread(target=service.serve_forever, daemon=True).start()
    trial = fields | dict(endpoint=f"http://127.0.0.1:{service.server_port}/v1")
    checked = call(
        action="change", panel="create:translation:openai", cmd="check", fields=trial
    )
    assert "连接成功" in checked["status"] and service.auth == "Bearer test-only"
    assert not prefs.ServiceStore().list()
    service.shutdown()
call(action="change", panel="create:translation:openai", cmd="submit", fields=fields)
store = prefs.ServiceStore()
key = store.list()[0]["id"]
assert "test-only" not in json.dumps(call(action="panel", value="edit:" + key))
fields.update(token="", name="Local")
call(action="change", panel="edit:" + key, cmd="submit", fields=fields)
assert store.load(key)["token"] == "test-only"
call(
    action="change",
    panel="term",
    cmd="submit",
    fields=dict(word="future", translation="未来", src="*", dst="*", flag="1"),
)
assert prefs.load(translate.CONFIG)[("future", "*", "*")][0] == "未来"
prefs.save(
    language_pairs=[["en", "zh-CN"]],
    screenshotToolbar={"toolbar": ["裁剪"]},
    ui_preset="paper",
)
call(action="save", text="future", result="未来")
assert call(action="records", value="book", query="FUTURE")["records"][0][1] == "未来"
path = root / "words.csv"
host.file("bookout", [path])
assert "future" in path.read_text()
call(action="change", panel="backup", cmd="backup", fields={})
file = host.backups.snapshots()[0]
assert file.is_file()
host.file("restore", [file])
call(action="change", panel="restore", cmd="restore", fields={})
assert call(action="records", value="book")["records"]
assert translate.prefs()["ui_preset"] == "paper"
print("services, glossary, search, export, backup/restore OK")
from PIL import Image, ImageDraw

image = Image.new("RGB", (640, 320), "white")
image.save(root / "original.png")
host.file("editor", [root / "original.png"])
for mode in (
    "box",
    "number",
    "blur",
    "redact",
    "pen",
    "line",
    "arrow",
    "circle",
    "highlight",
    "crop",
):
    ev = call(
        action="edit",
        points=[[10, 20], [220, 160]],
        mode=mode,
        stroke=[[12, 16], [20, 40]],
    )
    assert ev["dimensions"] == ((210, 140) if mode == "crop" else (640, 320))
assert call(action="undo")["dimensions"] == (640, 320)
assert call(action="redo")["dimensions"] == (210, 140)
assert Image.open(root / "original.png").size == (640, 320)
print("image operations, undo/redo OK")
from desktop_model import Model


class Mock(Model):
    def ask(self, msg, notify):
        assert len(msg["text"].encode("utf-16-le")) <= 4400
        return dict(result=msg["text"])


long = "A" * 2199 + "你🌱" * 2002 + " end."
assert Mock().translate(long, "en", lambda **v: None) == long
deltas = []
sample = "  First.\r\n\r\nSecond 🌱.\nGPUI test.   "
result = Mock().translate(
    sample, "en", lambda **ev: deltas.append(ev), terms={"GPUI": "UI"}
)
assert result == sample.replace("GPUI", "UI")
assert [d["completed"] for d in deltas] == [1, 2]
assert all(d["total"] == 3 for d in deltas)
assert "".join(d["delta"] for d in deltas) == sample[:sample.index("GPUI")]
assert Mock().translate(long, "en", lambda **ev: sys.exit(1), stream=False) == long


def interrupt():
    if deltas:
        raise InterruptedError()


deltas.clear()
try:
    Mock().translate("A\nB\nC", "en", lambda **ev: deltas.append(ev), check=interrupt)
except InterruptedError:
    assert len(deltas) == 1 and deltas[0]["delta"] == "A\n"
else:
    raise AssertionError("translation continued after cancellation")
print("long text segmentation OK")
if "--local" in sys.argv:
    print(
        call(
            action="translate",
            text="Hello world.",
            source="en",
            target="zh-CN",
            engine="configured",
        )
    )
    prefs.save(ocr_engine="tesseract", ocr_language="eng")
    from PIL import Image, ImageDraw, ImageFont

    image = Image.new("RGB", (750, 150), "white")
    ImageDraw.Draw(image).text(
        (20, 28),
        "Hello world",
        font=ImageFont.truetype("DejaVuSans.ttf", 54),
        fill="black",
    )
    image.save(root / "sample.png")
    assert "Hello" in host.ocr(root / "sample.png")
    translated = root / "translated.png"
    translate.overlay(root / "sample.png", translated, lambda text: "你好，世界")
    assert Image.open(translated).size == image.size
    assert Image.open(translated).tobytes() != image.tobytes()
    print("OCR and overlay OK")
if "--hy" in sys.argv:
    path = shared_helper() / "hy" / MODEL
    before = path.stat()
    assert before.st_size == 1133080448
    print(call(action="prepare"))
    for text, target in [("Hello", "zh-CN"), ("今天是晴天。", "en")]:
        r = call(action="translate", text=text, target=target, engine="hy")
        print(r)
        assert r["result"] != text
    after = path.stat()
    assert (before.st_ino, before.st_mtime_ns) == (after.st_ino, after.st_mtime_ns)
host.quit()
print("PASS")
