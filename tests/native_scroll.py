"""Drive the same capture path as a GPUI drag, using predictable desktop frames."""

import os, sys, tempfile, random
from pathlib import Path
from unittest.mock import patch
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.modules["PyQt6"] = None
with tempfile.TemporaryDirectory() as tmp:
    os.environ.update(XDG_CONFIG_HOME=tmp, XDG_DATA_HOME=tmp)
    from desktop_host import Host
    import desktop_tools

    host = Host()
    source = Image.frombytes(
        "RGB", (360, 510), random.Random(31).randbytes(360 * 510 * 3)
    )
    offsets = iter([0, 0, 80, 160, 210])

    def screen(host):
        y = next(offsets, 210)
        return source.crop((0, y, 360, y + 300))

    now = [0.0]

    def tick(n):
        now[0] += n

    with (
        patch.object(desktop_tools, "screen_frame", screen),
        patch("time.sleep", tick),
        patch("time.monotonic", lambda: now[0]),
    ):
        assert host.perform("scroll")["scroll"]
        event = host.edit("scroll", [(30, 20), (330, 270)])
        assert event["dimensions"] == (300, 460), event
        with Image.open(event["image"]) as result:
            assert result.tobytes() == source.crop((30, 20, 330, 480)).tobytes()
        try:
            host.edit("scroll", [(2, 2), (120, 122)])
        except ValueError as exc:
            assert "屏幕布局" in str(exc)
        else:
            raise AssertionError("invalid screen dimensions accepted")
    host.quit()
print("PASS scrolling capture, overlap pixels, screen resize")
