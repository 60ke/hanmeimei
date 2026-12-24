"""Offline contract tests for the two built-in providers and HTTPS proxy routing."""
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
profile = tempfile.TemporaryDirectory()
os.environ.update(XDG_CONFIG_HOME=profile.name, XDG_DATA_HOME=profile.name)
import desktop_online as online
from desktop_host import Host
from desktop_preferences import change
import translate as tr

assert online.selected({}) == "microsoft"
assert online.selected({"gpui_engine": "hy"}) == "hy"
host = Host()
events = []
host.send = lambda **e: events.append(e)
with patch("desktop_online.opener") as factory:
    def reply(req, timeout):
        query = parse_qs(urlsplit(req.full_url).query)
        if req.host == "edge.microsoft.com":
            assert query["to"] == ["zh-Hans"]
            text = json.loads(req.data)[0]
            return io.BytesIO(json.dumps([{"translations": [{"text": text}]}]).encode())
        assert req.host == "translate.googleapis.com" and query["tl"] == ["zh-CN"]
        return io.BytesIO(json.dumps([[[query["q"][0]]]]).encode())

    factory.return_value.open.side_effect = reply
    for engine in ("microsoft", "google"):
        host.request(dict(action="engine", value=engine))
        assert online.selected(tr.prefs()) == engine
        sample = "hello <test> & world\n\nnext line"
        assert host.translate(sample, dict(action="translate"))["result"] == sample
        assert events[-1]["completed"] == 1 and events[-1]["total"] == 2

connections = []
class Proxy(BaseHTTPRequestHandler):
    def do_CONNECT(self):
        connections.append(self.path)
        self.send_error(502)

    def log_message(self, *args):
        pass

with HTTPServer(("127.0.0.1", 0), Proxy) as proxy, patch.dict(os.environ, {"no_proxy": "", "NO_PROXY": ""}):
    threading.Thread(target=proxy.serve_forever, daemon=True).start()
    address = "http://127.0.0.1:" + str(proxy.server_port)
    change(host, "network", "proxy:manual", {"proxy_url": address})
    for engine in ("microsoft", "google"):
        try:
            host.translate("hello", dict(engine=engine))
        except ValueError as e:
            assert "代理" in str(e)
        else:
            raise AssertionError("proxy failure must not fall back to a direct connection")
    proxy.shutdown()
assert connections == ["edge.microsoft.com:443", "translate.googleapis.com:443"]
change(host, "network", "proxy:direct", {})
assert tr.prefs()["proxy_mode"] == "direct"
change(host, "network", "proxy:system", {})
assert tr.prefs()["proxy_mode"] == "system"
host.quit()
print("PASS built-in providers, stream, preferences, proxy and no silent fallback")
