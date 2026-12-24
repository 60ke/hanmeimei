"""Keyless web translation for the desktop, using the same endpoints as the extension."""
import html
import json
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode
from urllib.request import Request

from desktop_model import segments
from network import opener

ENGINES = ("microsoft", "google", "hy", "configured")


def selected(cfg):
    value = cfg.get("gpui_engine")
    return value if value in ENGINES else "microsoft"


def request(engine, text, source, target):
    if engine == "microsoft":
        languages = {"zh-CN": "zh-Hans", "zh-TW": "zh-Hant", "auto": ""}
        query = urlencode({"from": languages.get(source, source),
                           "to": languages.get(target, target), "isEnterpriseClient": "false"})
        return Request("https://edge.microsoft.com/translate/translatetext?" + query,
                       json.dumps([html.escape(text, quote=False)]).encode(),
                       {"Content-Type": "application/json"})
    if engine == "google":
        query = urlencode(dict(client="gtx", sl=source, tl=target, dt="t", q=text))
        return Request("https://translate.googleapis.com/translate_a/single?" + query)
    raise ValueError("不支持的在线翻译服务")


def translate(engine, text, source, target, cfg, terms, check, notify):
    client = opener(config=cfg)
    parts = list(segments(text, terms))
    total = sum(work for _, work in parts)
    cache, out = {}, []
    done = sent = 0
    for part, work in parts:
        check()
        if not work:
            out.append(part)
            continue
        key = part.strip()
        if key not in cache:
            try:
                with client.open(request(engine, key, source, target), timeout=18) as response:
                    data = json.load(response)
                if engine == "microsoft":
                    result = html.unescape(data[0]["translations"][0]["text"])
                else:
                    result = "".join(row[0] for row in data[0] if row and row[0])
                if not result.strip():
                    raise ValueError()
            except HTTPError as e:
                raise ValueError(f"翻译服务返回 HTTP {e.code}，请检查网络代理或稍后重试") from e
            except (URLError, OSError) as e:
                raise ValueError("无法连接翻译服务，请检查网络和代理设置") from e
            except (ValueError, KeyError, TypeError, IndexError, AttributeError) as e:
                raise ValueError("翻译服务未返回有效译文，请稍后重试") from e
            cache[key] = result
        check()
        out.append(part.replace(key, cache[key], 1))
        done += 1
        if notify and done < total:
            notify(delta="".join(out[sent:]), completed=done, total=total)
            sent = len(out)
    return "".join(out)
