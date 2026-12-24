"""Exercise KDE hold/toggle and focus-safe delivery without recording user audio."""

import sys, os, tempfile
from unittest.mock import patch, MagicMock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.modules["PyQt6"] = None
with tempfile.TemporaryDirectory() as tmp:
    os.environ.update(XDG_CONFIG_HOME=tmp, XDG_DATA_HOME=tmp)
    from desktop_host import Host
    from desktop_platform import Platform
    import desktop_tools as tools, desktop_preferences as prefs

    host = Host()
    adapter = Platform(host)
    with patch.object(host, "start") as start, patch.object(tools, "perform"):
        for mode in ["hold", "toggle"]:
            prefs.save(voice_trigger=mode)
            adapter.action("voice")
            stop = adapter.recording[1]
            adapter.action("voice")
            assert not stop.is_set()
            adapter.release("voice")
            assert stop.is_set() == (mode == "hold")
            if mode == "toggle":
                adapter.action("voice")
                adapter.release("voice")
                assert stop.is_set()
            start.call_args.args[0]()
            assert adapter.recording is None
    with (
        patch.object(host, "present"),
        patch("asr_models.recognize", return_value="sample"),
        patch("voice_options.capture_target") as focus,
        patch("subprocess.Popen") as proc,
    ):
        recorder = proc.return_value.__enter__.return_value
        recorder.poll.return_value = None

        def finish(timeout):
            proc.call_args.args[0][-1].write_bytes(bytes(80))
            return None, b""

        recorder.communicate.side_effect = finish
        node = MagicMock()
        node.get_n_selections.return_value = 0
        target = ("original", node, 2, 4)
        prefs.save(voice_output="paste")
        focus.side_effect = [target, None, target, target]
        assert tools.perform(host, "voice", stop)["clipboard"] == "sample"
        node.insert_text.assert_not_called()
        assert "clipboard" not in tools.perform(host, "voice", stop)
        node.insert_text.assert_called_once_with(2, "sample", 6)
    host.quit()
print("PASS hold, toggle, repeat suppression, changed target fallback and safe insert")
