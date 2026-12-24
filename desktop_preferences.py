"""UI-neutral preference panels. Only allow documented keys and operations."""

import json, uuid
import desktop_login
from pathlib import Path
import translate
from services_ui import ServiceStore, PROVIDERS
from plugins_ui import PluginCatalog
from backup_tools import SECTIONS, atomic_write
from glossary_terms import load, read_rows, serialize, HEADER
from service_order import choices, records, save_order

ACCENTS = {
    "blue": ("蓝色", 0x1447E6),
    "purple": ("紫色", 0x8200DB),
    "fuchsia": ("品红", 0xA800B7),
    "rose": ("玫红", 0xC70036),
    "amber": ("琥珀色", 0xBD5000),
    "green": ("绿色", 0x008236),
    "cyan": ("青色", 0x007595),
    "stone": ("石色", 0x1C1917),
}
SELECTION = [
    ("local-selection", "翻译", "译"),
    ("translate-copy", "翻译并复制", "译⧉"),
    ("replace", "翻译并替换", "⇄"),
    ("speak", "朗读", "◖))"),
    ("copy-selection", "复制", "⧉"),
    ("paste", "粘贴", "▤"),
    ("close", "关闭", "×"),
]


def selection_buttons(cfg):
    from desktop_locale import captions

    labels = captions(cfg)
    mode = cfg.get("selection_display", "text")
    result = []
    for action, title, symbol in SELECTION:
        if action not in ("local-selection", "close") and not cfg.get(
            "selection_actions", {}
        ).get(title, title in ("复制", "粘贴")):
            continue
        label = labels.get(title, title)
        result.append(
            [
                action,
                symbol
                if mode == "icon"
                else label
                if mode == "text"
                else symbol + " " + label,
            ]
        )
    return result


FLAGS = {
    "auto_window_size": ("按译文长度调整窗口", False),
    "show_preprocessed": ("在原文区显示预处理结果", False),
    "ocr_panel": ("识别后显示结果面板", True),
    "ocr_close_on_blur": ("识别结果失焦时收起", False),
    "voice_translate": ("语音识别后翻译", False),
    "voice_polish": ("使用已配置的语音润色服务", False),
    "online_detection": ("允许在线语言检测", False),
    "render_markdown": ("渲染 Markdown 译文", False),
    "auto_copy": ("翻译后自动复制", False),
    "remember_source": ("记住上次原文", False),
    "glossary_enabled": ("使用术语库", True),
    "join_lines": ("合并单个换行", False),
    "split_underscore": ("拆分下划线", False),
    "split_hyphen": ("拆分连字符", False),
    "split_lower_camel": ("拆分小驼峰", False),
    "split_upper_camel": ("拆分大驼峰", False),
    "ocr_join_lines": ("识别后合并换行", False),
    "ocr_auto_copy": ("识别后自动复制", False),
    "save_captures": ("保存截图", False),
    "ocr_merge_paragraphs": ("图片翻译合并段落", True),
    "notify_auto_copy": ("自动复制通知", False),
    "disable_fullscreen_shortcuts": ("全屏时暂停快捷键", False),
}


def save(**values):
    atomic_write(
        translate.CONFIG / "settings.json",
        json.dumps(translate.prefs() | values, ensure_ascii=False).encode(),
    )


def field(title, key, value="", secret=False):
    return dict(title=title, key=key, value=str(value), secret=secret)


def link(title, key, active=False):
    return dict(title=title, key=key, active=active)


def presentation():
    from desktop_locale import captions
    from profile_options import normalize

    cfg = translate.prefs()
    return dict(
        captions=captions(cfg),
        accent=ACCENTS.get(cfg.get("ui_accent"), ("", 0))[1],
        source_font=cfg.get("source_font", cfg.get("ui_font","")),
        result_font=cfg.get("result_font", cfg.get("ui_font","")),
        source_size=cfg.get("source_size",16), result_size=cfg.get("result_size",18),
        mode=cfg.get("desktop_mode","system"),
        locale=dict((code,title) for title,code in __import__("desktop_locale").LOCALES).get(cfg.get("ui_language","system"),"跟随系统"),
        login=desktop_login.entry().exists(), tray_close=cfg.get("tray_close",True),
        scale={"small": 0.90, "large": 1.18}.get(cfg.get("ui_font_size"), 1.0),
        auto_size=bool(cfg.get("auto_window_size")),
        ocr_close=bool(cfg.get("ocr_close_on_blur")),
        toolbar=normalize(cfg.get("screenshotToolbar")),
        hide_source=cfg.get("hide_source", False),
        hide_languages=cfg.get("hide_languages", False),
        close_blur=cfg.get("close_on_blur", False) and not cfg.get("gpui_pin", False),
        enter_submit=cfg.get("gpui_enter", False),
    )


def sections(host, page):
    cfg = translate.prefs()
    buttons = []
    fields = []
    note = ""
    submit = ""

    def add(label, key, on=False):
        buttons.append(link(label, key, on))

    def edit(label, key, value="", secret=False):
        fields.append(field(label, key, value, secret))

    kind, _, ident = page.partition(":")
    if kind == "advanced":
        for key, label in [
            ("translation", "自定义翻译服务"), ("network", "网络代理"),
            ("voice", "语音输入"), ("speech", "语音朗读"),
            ("general", "文本与行为"), ("keys", "全局快捷键"),
            ("selectionbar", "划词工具栏"), ("glossary", "术语库"),
            ("appearance", "窗口与启动"), ("typography", "字体与强调色"),
            ("languages", "常用语言"), ("locale", "界面语言"),
            ("ocr", "图片识别"), ("ocrlang", "识别语言"),
            ("toolbar", "截图工具栏"), ("effects", "截图与导出"),
            ("wordbooks", "生词服务"), ("sync", "生词同步"),
            ("backup", "备份与恢复"), ("webdav", "WebDAV 备份"),
            ("retention", "历史记录"), ("plugins", "插件管理"),
        ]:
            add(label, "open:" + key)
    elif kind == "selectionfilter":
        for mode, label in [("deny", "排除下列应用"), ("allow", "仅在下列应用启用")]:
            add(label, "filter:" + mode, cfg.get("selection_filter", "deny") == mode)
        edit(
            "应用 ID · 使用英文逗号分隔",
            "apps",
            ",".join(cfg.get("selection_apps", [])),
        )
        submit = "保存应用范围"
    elif kind == "general":
        add("划词应用范围", "open:selectionfilter")
        for key, (title, default) in FLAGS.items():
            add(title, "flag:" + key, cfg.get(key, default))
        note = "高亮的选项已开启。"
    elif kind in ("translation", "ocr", "speech"):
        from speech_cloud import settings

        key = {"translation": "engine", "ocr": "ocr_engine", "speech": "service"}[kind]
        val = (
            settings(translate.CONFIG).get(key, "")
            if kind == "speech"
            else cfg.get(key, "local" if kind == "translation" else "paddle")
        )
        for label, code in choices(translate.CONFIG, kind) + [
            ("按服务顺序尝试", "ordered")
        ]:
            add(label, "use:" + code, code == val)
        add("调整顺序", "open:order:" + kind)
        if kind == "translation":
            add("选择显示的服务", "open:visible")
            add("语言检测服务", "open:detector")
        add("添加服务", "open:new:" + kind)
        for item in ServiceStore().list():
            add("编辑 " + item["name"], "open:edit:" + item["id"])
        if kind == "translation":
            add("安装 ECDICT 离线词典", "confirm:dictionary")
            add("安装扩展词典", "confirm:dictionary_extended")
        if kind == "speech":
            add("本地音色和语速", "open:voiceout")
        if kind == "ocr":
            add("识别语言", "open:ocrlang")
        note = {"translation":"切换到「已配置服务」后使用下方服务。", "ocr":"选择截图和图片中的文字识别服务。", "speech":"选择朗读服务。"}[kind]
    elif kind == "order":
        pairs = records(translate.CONFIG, ident)
        lookup = {code: name for name, code in choices(translate.CONFIG, ident)}
        for code in lookup:
            if code not in dict(pairs):
                pairs.append((code, False))
        for i, (code, on) in enumerate(pairs):
            add(f"{i + 1}  " + lookup.get(code, code), "enabled:" + str(i), on)
            if i:
                add("↑ " + lookup.get(code, code), "up:" + str(i))
        note = "点击名称启用或停用，点击箭头前移。"
    elif kind == "new":
        import vendor_services, vendor_speech
        from services_ui import IMAGE_SERVICES

        for k, (label, _) in PROVIDERS.items():
            if ident == "ocr" and k not in IMAGE_SERVICES:
                continue
            if (ident == "speech") != (k in vendor_speech.TTS):
                continue
            if ident == "translation" and k in vendor_services.OCR:
                continue
            add(label, "open:create:" + ident + ":" + k)
    elif kind in ("create", "edit"):
        if kind == "edit":
            item = ServiceStore().load(ident)
            add("删除此服务", "confirm:remove_service")
        else:
            purpose, k = ident.split(":", 1)
            name, url = PROVIDERS[k]
            item = dict(name=name, endpoint=url, model="")
        edit("服务名称", "name", item["name"])
        edit("API 地址", "endpoint", item["endpoint"])
        edit("模型 / 帐户标识", "model", item["model"])
        edit("API Key · 留空保留已有密钥", "token", "", True)
        edit(
            "高级参数 JSON",
            "options",
            json.dumps(item.get("options", {}), ensure_ascii=False),
        )
        submit = "保存服务"
    elif kind == "visible":
        hidden = cfg.get("translation_hidden_services", [])
        for title, code in choices(translate.CONFIG, "translation"):
            add(title, "visibility:" + code, code not in hidden)
        note = "启用按顺序尝试后，显示所选的各项结果。"
    elif kind == "detector":
        add(
            "使用在线语言检测",
            "flag:online_detection",
            cfg.get("online_detection", False),
        )
        for item in ServiceStore().list():
            if item["kind"] in ("google","bing"):
                add(
                    item["name"],
                    "detector:" + item["id"],
                    cfg.get("detector_id") == item["id"],
                )
        note = "仅已配置服务模式可使用联网检测。混元本地模式保持离线。"
    elif kind == "network":
        for code, label in [
            ("system", "跟随系统"),
            ("direct", "直接连接"),
            ("manual", "手动代理"),
        ]:
            add(label, "proxy:" + code, cfg.get("proxy_mode", "system") == code)
        edit("代理地址", "proxy_url", cfg.get("proxy_url", ""))
        note = "微软和 Google 翻译共用此设置。先输入代理地址，再点「手动代理」启用，例如 http://127.0.0.1:7890。"
        submit = "保存地址"
    elif kind == "ocrlang":
        edit("Tesseract 语言", "ocr_language", cfg.get("ocr_language", "chi_sim+eng"))
        edit("Paddle 语言", "paddle_language", cfg.get("paddle_language", "auto"))
        submit = "保存识别语言"
    elif kind == "voice":
        if __import__("sys").platform == "linux":
            import asr_models

            for value, label in [
                ("hold", "按住快捷键录音"),
                ("toggle", "再次按键结束"),
            ]:
                add(
                    label, "trigger:" + value, cfg.get("voice_trigger", "hold") == value
                )
            edit("麦克风 · 留空使用默认设备", "microphone", cfg.get("microphone", ""))
            for model in asr_models.MODELS_BY_ID:
                add(
                    model, "asr:" + model, cfg.get("asr_model", "whisper-tiny") == model
                )
            add("下载 / 校验语音模型", "confirm:download_asr")
        for value, label in [
            ("preview", "预览"),
            ("copy", "复制"),
            ("paste", "写入原输入框"),
        ]:
            add(label, "delivery:" + value, cfg.get("voice_output", "preview") == value)
        edit(
            "语音语言 · auto / zh / en",
            "voice_language",
            cfg.get("voice_language", "auto"),
        )
        edit("菜单录音时长（秒）", "seconds", cfg.get("seconds", 6))
        edit(
            "Whisper 模型文件",
            "whisper_path",
            cfg.get("whisper_path", str(translate.MODELS / "ggml-tiny.bin")),
        )
        edit("语音翻译目标", "voice_target", cfg.get("voice_target", "zh-CN"))
        edit("润色服务地址", "voice_endpoint", cfg.get("voice_endpoint", ""))
        edit("润色模型", "voice_model", cfg.get("voice_model", ""))
        edit("润色 API Key · 留空保留", "voice_api_key", "", True)
        note = "启用语音润色或翻译后，识别文本可能发送到所选服务。"
        submit = "保存录音设置"
    elif kind == "voiceout":
        from speech_service import SpeechStore

        voice = next(iter(SpeechStore().list()), {})
        edit("eSpeak 音色", "voice", voice.get("voice", "en-us"))
        edit("语速", "speed", voice.get("speed", 175))
        submit = "保存系统音色"
    elif kind == "retention":
        from records import KINDS

        for k, on in host.store.enabled().items():
            add(KINDS.get(k, k), "retain:" + k, on)
        edit("最大历史条数", "limit", host.store.max_entries())
        submit = "确认调整并清理超出部分"
    elif kind == "keys":
        if not host.keys:
            note = "当前会话未提供系统快捷键服务。"
        else:
            add("新增语言组合", "open:pair")
            for key, label in host.keys.actions.items():
                add(label + "  " + host.keys.text(key), "open:key:" + key)
    elif kind == "pair":
        edit("首选目标语言代码", "primary", "zh-CN")
        edit("备用目标语言代码", "fallback", "en")
        note = "选择两个不同的语言代码，例如 zh-CN、en、ja。保存后可设置快捷键。"
        submit = "创建语言组合"
    elif kind == "key":
        if ident.startswith("language-pair/"):
            add("删除语言组合", "confirm:droppair")
        edit(host.keys.actions[ident], "shortcut", host.keys.text(ident))
        submit = "应用快捷键"
        note = "例如 Alt+G，留空解除绑定。"
    elif kind == "glossary":
        add("新增术语", "open:term")
        add("导入 CSV", "file:terms")
        add("导出 CSV", "file:termsout")
        for i, (key, (value, on)) in enumerate(load(translate.CONFIG).items()):
            add(key[0] + " → " + value, "open:term:" + str(i), on)
    elif kind == "term":
        entry = (
            list(serialize(load(translate.CONFIG)))[int(ident)]
            if ident
            else ["", "", "*", "*", "1"]
        )
        for title, k, v in zip(
            HEADER, ["word", "translation", "src", "dst", "flag"], entry
        ):
            edit(title, k, v)
        if ident:
            add("删除术语", "confirm:remove_term")
        note = "语言代码可填 en、zh-CN 或 *。启用填 1，停用填 0。"
        submit = "保存术语"
    elif kind == "plugins":
        add("安装 .mplugin", "file:install")
        for pkg in PluginCatalog().list():
            add(pkg.get("displayName") or pkg["id"], "open:plugin:" + pkg["id"])
        note = "仅安装信任的插件。服务仍由原有隔离运行时执行。"
    elif kind == "plugin":
        cat = PluginCatalog()
        pkg = next(i for i in cat.list() if i["id"] == ident)
        for service in pkg["services"]:
            add(
                service["id"],
                "open:pluginsettings:" + json.dumps([ident, service["id"]]),
            )
        if pkg.get("updateUrl"):
            add("检查更新", "checkupdate")
        add("卸载插件", "confirm:remove_plugin")
    elif kind == "pluginsettings":
        shared, local = PluginCatalog().settings(*json.loads(ident))
        edit("共享配置 JSON", "shared", json.dumps(shared), True)
        edit("服务配置 JSON", "local", json.dumps(local), True)
        submit = "保存插件配置"
    elif kind == "backup":
        add("创建本地备份", "backup")
        add("从文件恢复", "file:restore")
        add("导出生词 CSV", "file:bookout")
        add("导入生词 CSV", "file:bookin")
        note = "备份包括配置、术语、插件、历史及生词，服务密钥不导出。恢复前会保留当前快照。"
    elif kind == "vision":
        import capture_api

        for service in capture_api.vision_services():
            add("使用 " + service["name"], "open:visionask:" + service["id"])
        if not buttons:
            note = "请先在翻译服务中配置支持图片的模型。"
    elif kind == "visionask":
        edit("问题", "question", "请描述这张图片中的内容。")
        note = "提交后当前图片和问题会发送至所选服务。"
        submit = "发送图片并提问"
    elif kind == "languages":
        from languages import LANGUAGES
        from language_options import enabled_codes

        selected = enabled_codes(cfg)
        for label, code in LANGUAGES[1:]:
            add(label, "lang:" + code, code in selected)
        note = "已开启的语言会优先显示在翻译窗口中。"
    elif kind == "effects":
        style = cfg.get("annotationStyle", {})
        effects = cfg.get("screenshotEffects", {})
        export = cfg.get("imageExport", {})
        for key, label in [
            ("roundedCorners", "圆角"),
            ("shadow", "阴影"),
            ("quickSave", "快捷保存"),
            ("closeAfter", "导出后返回翻译"),
            ("fillEnabled", "填充形状"),
        ]:
            add(label, "effect:" + key, (effects | style | export).get(key, False))
        for key, label, val in [
            ("cornerRadius", "圆角半径", 12),
            ("shadowSize", "阴影大小", 16),
            ("annotationColor", "标注颜色", "#ed3d37"),
            ("fillColor", "填充颜色", "#ffdab9"),
            ("fontSize", "字号", 24),
            ("strokeWidth", "线宽", 3),
            ("mosaicBlockSize", "马赛克大小", 16),
            ("directory", "快捷保存目录", ""),
            ("format", "图片格式 · png / jpg / webp", "png"),
        ]:
            edit(label, key, (effects | style | export).get(key, val))
        submit = "保存导出选项"
    elif kind == "typography":
        for key, (label, _) in {"preset": ("跟随主题", 0), **ACCENTS}.items():
            add(label, "accent:" + key, cfg.get("ui_accent", "preset") == key)
        for key, label in [("small", "小号"), ("standard", "标准"), ("large", "大号")]:
            add(label, "fontscale:" + key, cfg.get("ui_font_size", "standard") == key)

    elif kind == "selectionbar":
        for key, label in [
            ("icon", "仅图标"),
            ("text", "仅文字"),
            ("both", "图标与文字"),
        ]:
            add(label, "display:" + key, cfg.get("selection_display", "text") == key)
        add("纵向排列", "vertical", cfg.get("selection_vertical", False))
        add("双击选词触发", "double", cfg.get("selection_double", True))
        for key, name, _ in SELECTION[1:-1]:
            add(
                name,
                "assist:" + key,
                cfg.get("selection_actions", {}).get(name, name in ("复制", "粘贴")),
            )
        add("应用范围", "open:selectionfilter")
        edit("水平偏移", "dx", cfg.get("selection_dx", 12))
        edit("垂直偏移", "dy", cfg.get("selection_dy", 12))
        note = "位置偏移适用于 KDE Wayland。双击过滤需桌面提供点击事件。"
        submit = "保存偏移"
    elif kind == "locale":
        from desktop_locale import LOCALES

        for name, code in LOCALES:
            add(name, "locale:" + code, cfg.get("ui_language", "zh") == code)
    elif kind == "toolbar":
        from profile_options import normalize

        order = normalize(cfg.get("screenshotToolbar"))
        add("恢复默认", "resetbar")
        note = "点击工具切换到主栏或更多。上下箭头调整同组顺序。"
        for group in ("toolbar", "more"):
            for index, name in enumerate(order[group]):
                if name == "更多":
                    continue
                code = f"{group}/{index}"
                add(
                    ("主栏 · " if group == "toolbar" else "更多 · ") + name,
                    "movebar:" + code,
                    group == "toolbar",
                )
                add("↑ " + name, "upbar:" + code)
                add("↓ " + name, "downbar:" + code)
    elif kind == "placement":
        for source, title in [
            ("input_position", "输入"),
            ("selection_position", "划词与截图"),
        ]:
            for mode, label in [
                ("screen-center", "屏幕居中"),
                ("cursor", "跟随鼠标"),
                ("remember-last", "记住上次位置"),
            ]:
                add(
                    title + " · " + label,
                    "position:" + source + "/" + mode,
                    cfg.get(
                        source,
                        "cursor" if source == "selection_position" else "screen-center",
                    )
                    == mode,
                )
        note = "窗口定位使用 KDE Wayland 的可用区域，其他桌面由系统安排。"
    elif kind == "trayclick":
        for key, label in [
            ("input", "文本翻译"),
            ("open-settings", "打开设置"),
            ("capture", "选区截图"),
            ("ocr", "截图识别"),
            ("shot", "截图翻译"),
        ]:
            add(label, "trayclick:" + key, cfg.get("tray_action", "input") == key)
    elif kind == "appearance":
        if __import__("sys").platform == "linux":
            add("窗口位置", "open:placement")
            add("托盘单击操作", "open:trayclick")
        for k, label in [
            ("open_settings_on_start", "启动时打开设置"),
            ("remember_source", "保留最近原文"),
            ("gpui_pin", "启动时置顶"),
            ("hide_source", "划词和截图翻译时隐藏原文"),
            ("hide_languages", "划词和截图翻译时隐藏语言栏"),
            ("close_on_blur", "输入窗口失去焦点时收起"),
            ("gpui_enter", "按 Enter 翻译，Shift + Enter 换行"),
            ("gpui_background", "启动时收至托盘"),
        ]:
            add(label, "appearance:" + k, cfg.get(k, False))
        note = "窗口置顶与启动选项在下次启动时生效。"
    elif kind == "wordbooks":
        add("安装 ECDICT 离线词典", "confirm:dictionary")
        add("AnkiConnect", "open:anki")
        add("欧路词典", "open:eudic")
        add("安装生词插件", "open:plugins")
        note = "在翻译结果下方点击「发送」选择目标，确认后仅导出当前词条。"
    elif kind == "sendword":
        from plugin_choice import plugin_services
        import wordbook

        for label, k in [
            ("AnkiConnect", "anki"),
            ("欧路词典", "eudic"),
        ] + plugin_services("wordbook"):
            if k.startswith("mplugin:") or wordbook.config_path(k).exists():
                add("发送至 " + label, "confirm:exportword:" + k)
        add("配置生词服务", "open:wordbooks")
        note = "仅发送本次原文与译文。"
    elif kind in ("anki", "eudic", "webdav"):
        import wordbook

        file = translate.CONFIG / (kind + ".json")
        obj = json.loads(file.read_text()) if file.exists() else {}
        defaults = {
            "webdav": {"url": "", "username": "", "password": ""},
            "anki": wordbook.DEFAULTS,
            "eudic": {"category": "0", "language": "en", "token": ""},
        }[kind]
        labels = dict(
            url="目录地址",
            username="用户名",
            password="密码",
            endpoint="AnkiConnect 地址",
            deck="牌组",
            model="笔记类型",
            front="正面字段",
            back="背面字段",
            key="API Key",
            category="生词本 ID",
            language="语言",
            token="令牌",
        )
        for k, v in defaults.items():
            secret = k in ("key", "token", "password")
            edit(labels[k], k, "" if secret else obj.get(k, v), secret)
        submit = "保存配置"
        note = "密钥留空会保留原值。"
        if kind == "webdav" and obj:
            add("浏览远程备份", "listdav")
            add("上传当前备份", "confirm:upload")
    elif kind == "sync":
        import vocabulary_sync as vs

        for key, title in vs.PROVIDERS.items():
            add(title, "open:remote:" + key, key in vs.connections())
        note = "同步由你手动发起，需要 gh 或已配置的 rclone。"
    elif kind == "remote":
        import vocabulary_sync as vs

        edit("私密 Gist ID 或远程路径", "remote", vs.connections().get(ident, ""))
        submit = "验证并连接"
        if ident == "gist":
            add("创建私密 Gist", "confirm:create_gist")
        if ident in vs.connections():
            add("同步生词", "confirm:sync")
    return dict(panel=page, fields=fields, buttons=buttons, note=note, submit=submit)


def write_terms(items):
    atomic_write(
        translate.CONFIG / "glossary.tsv",
        "".join("\t".join(r) + "\n" for r in serialize(items)).encode(),
    )


def change(host, page, cmd, f):
    cfg = translate.prefs()
    kind, _, ident = page.partition(":")
    action, _, key = cmd.partition(":")
    msg = "已保存"
    if action == "flag" and key in FLAGS:
        value = not cfg.get(key, FLAGS[key][1])
        save(
            **(
                {key: value, "copy_result_mode": "translated" if value else "off"}
                if key == "auto_copy"
                else {key: value}
            )
        )
    elif action in ("dictionary", "dictionary_extended"):
        import english_dictionary, sys

        args = [sys.executable, english_dictionary.__file__] + (
            ["--extended"] if action == "dictionary_extended" else []
        )
        host.start(
            lambda: dict(status=host.run(args, timeout=3600) or "词典已安装"),
            "正在准备离线词典…",
        )
        return
    elif action == "visibility":
        hidden = set(cfg.get("translation_hidden_services", []))
        hidden.symmetric_difference_update([key])
        save(translation_hidden_services=sorted(hidden))
    elif action == "detector":
        ServiceStore().load(key)
        save(detector_id=key)
    elif action == "droppair" and ident.startswith("language-pair/"):
        pair = ident.split("/")[1:]
        host.keys.remove(ident)
        save(
            language_pairs=[row for row in cfg.get("language_pairs", []) if row != pair]
        )
        page = "keys"
    elif action == "trigger" and key in ("hold", "toggle"):
        save(voice_trigger=key)
    elif action == "delivery" and key in ("preview", "copy", "paste"):
        save(voice_output=key)
    elif action == "asr":
        import asr_models

        if key in asr_models.MODELS_BY_ID:
            save(asr_model=key)
    elif action == "download_asr":
        import asr_models

        model = cfg.get("asr_model", "whisper-tiny")
        host.start(
            lambda: dict(
                status=host.run(
                    [__import__("sys").executable, asr_models.__file__, model],
                    timeout=3600,
                )
                or "语音模型已就绪"
            ),
            "正在准备语音模型…",
        )
        return
    elif action == "lang":
        from language_options import enabled_codes
        from languages import LANGUAGES

        codes = enabled_codes(cfg)
        if key in codes:
            codes.remove(key)
        else:
            codes.append(key)
        if not codes:
            raise ValueError("请至少保留一种语言")
        save(enabled_languages=codes)
        host.send(
            languages=sorted(
                LANGUAGES, key=lambda item: item[1] != "auto" and item[1] not in codes
            )
        )
    elif action == "effect":
        for group, valid in [
            ("annotationStyle", ("fillEnabled",)),
            ("imageExport", ("quickSave", "closeAfter")),
            ("screenshotEffects", ("roundedCorners", "shadow")),
        ]:
            if key in valid:
                current = cfg.get(group, {})
                save(**{group: current | {key: not current.get(key, False)}})
    elif action == "accent" and key in [*ACCENTS, "preset"]:
        save(ui_accent=key)
    elif action == "fontscale" and key in ("small", "standard", "large"):
        save(ui_font_size=key)
    elif action == "display" and key in ("icon", "text", "both"):
        save(selection_display=key)
    elif action == "vertical":
        save(selection_vertical=not cfg.get("selection_vertical", False))
    elif action == "double":
        save(selection_double=not cfg.get("selection_double", True))
    elif action == "assist":
        name = next(name for item, name, _ in SELECTION[1:-1] if item == key)
        selected = cfg.get("selection_actions", {})
        save(
            selection_actions=selected
            | {name: not selected.get(name, name in ("复制", "粘贴"))}
        )
    elif action == "locale":
        from desktop_locale import LOCALES

        if key not in dict(LOCALES).values():
            raise ValueError("未知语言")
        save(ui_language=key)
        host.send(**presentation())
    elif action in ("resetbar", "movebar", "upbar", "downbar"):
        from profile_options import normalize

        bar = normalize(None if action == "resetbar" else cfg.get("screenshotToolbar"))
        if action != "resetbar":
            group, idx = key.split("/")
            row = bar[group]
            i = int(idx)
            if action == "movebar":
                bar["more" if group == "toolbar" else "toolbar"].append(row.pop(i))
            else:
                dest = i + (-1 if action == "upbar" else 1)
                if 0 <= dest < len(row):
                    row[i], row[dest] = row[dest], row[i]
        save(screenshotToolbar=bar)
        host.send(**presentation())
    elif action == "position":
        field, mode = key.split("/")
        if field in ("input_position", "selection_position") and mode in (
            "cursor",
            "screen-center",
            "remember-last",
        ):
            save(**{field: mode})
    elif action == "trayclick" and key in (
        "input",
        "open-settings",
        "capture",
        "ocr",
        "shot",
    ):
        save(tray_action=key)
    elif action == "appearance" and key in (
        "hide_source",
        "hide_languages",
        "close_on_blur",
        "gpui_enter",
        "open_settings_on_start",
        "remember_source",
        "gpui_pin",
        "gpui_background",
    ):
        save(**{key: not cfg.get(key, False)})
        host.send(**presentation())
    elif action == "checkupdate":
        import plugin_updates

        item = PluginCatalog().metadata(ident)
        update = plugin_updates.check(item)
        if update:
            host.update = (item, update)
            host.send(
                panel=page,
                buttons=[link("安装 " + update["version"], "confirm:installupdate")],
                note=update.get("notes", "")[:400],
            )
            return
        msg = "已是最新版本"
    elif action == "installupdate":
        import plugin_updates

        plugin_updates.install(PluginCatalog(), *host.update)
        host.update = None
        msg = "插件已更新"
    elif action == "exportword":
        import wordbook

        source, result = host.export_word
        if key.startswith("mplugin:"):
            from plugin_choice import add_word_if_selected

            add_word_if_selected(key, source, result)
        elif key == "anki":
            wordbook.add(json.loads(wordbook.config_path().read_text()), source, result)
        elif key == "eudic":
            wordbook.add_eudic(
                json.loads(wordbook.config_path(key).read_text()), source
            )
        msg = "已发送"
    elif action in ("listdav", "upload", "getdav"):
        from webdav_backup import WebDAV

        dav = WebDAV(**json.loads((translate.CONFIG / "webdav.json").read_text()))
        if action == "upload":
            dav.upload(host.backups.snapshot(SECTIONS))
            msg = "备份已上传"
        if action == "listdav":
            host.send(
                panel="webdav",
                buttons=[link(name, "getdav:" + name) for name in dav.list()],
                note="选择备份以下载并校验，恢复前需要确认。",
            )
            return
        if action == "getdav":
            path = dav.download(key, Path(host.temp.name))
            host.send(**host.file("restore", [path]))
            return
    elif action == "filter" and key in ("allow", "deny"):
        save(selection_filter=key)
    elif action == "proxy" and key in ("manual", "system", "direct"):
        if key == "manual":
            from network import opener
            address = f.get("proxy_url", cfg.get("proxy_url", "")).strip()
            opener(config={"proxy_mode": "manual", "proxy_url": address})
            save(proxy_mode=key, proxy_url=address)
        else:
            save(proxy_mode=key)
    elif action == "use":
        if kind == "speech":
            from speech_cloud import settings

            atomic_write(
                translate.CONFIG / "speech-output.json",
                json.dumps(settings(translate.CONFIG) | dict(service=key)).encode(),
            )
        elif kind == "translation":
            save(engine=key, gpui_engine="configured")
            host.send(engine="configured")
        elif kind == "ocr":
            save(ocr_engine=key)
    elif action in ("up", "enabled"):
        pairs = records(translate.CONFIG, ident)
        for _, code in choices(translate.CONFIG, ident):
            if code not in dict(pairs):
                pairs.append((code, False))
        i = int(key)
        code, on = pairs[i]
        if action == "enabled":
            pairs[i] = (code, not on)
        elif i > 0:
            pairs[i - 1], pairs[i] = pairs[i], pairs[i - 1]
        save_order(translate.CONFIG, ident, pairs)
    elif action == "retain":
        opts = host.store.enabled()
        opts[key] = not opts[key]
        host.store.set_enabled(opts)
    elif action == "backup":
        msg = "备份已创建  " + str(host.backups.snapshot(SECTIONS))
    elif action == "remove_plugin":
        PluginCatalog().remove(ident)
        page = "plugins"
    elif action == "remove_service":
        ServiceStore().delete(ident)
        page = "translation"
    elif action == "remove_term" or kind == "term" and action == "submit":
        entries = load(translate.CONFIG)
        if ident:
            del entries[list(entries)[int(ident)]]
        if action == "submit":
            item = read_rows(
                [[f[k] for k in ("word", "translation", "src", "dst", "flag")]]
            )
            if entries.keys() & item.keys():
                raise ValueError("术语已存在")
            entries.update(item)
        write_terms(entries)
        page = "glossary"
    elif action in ("create_gist", "sync") or kind == "remote" and action == "submit":
        import subprocess, sys

        params = (
            ["create", "gist"]
            if action == "create_gist"
            else ["sync", ident]
            if action == "sync"
            else ["connect", ident, f["remote"]]
        )
        result = subprocess.run(
            [sys.executable, Path(__file__).with_name("vocabulary_sync.py"), *params],
            capture_output=True,
            text=True,
            timeout=180,
        )
        if result.returncode:
            raise ValueError(result.stderr.strip()[-240:])
        msg = result.stdout.strip()
    elif action in ("submit", "check"):
        if kind == "typography":
            save(ui_font=f["ui_font"].strip()[:100])
        elif kind == "selectionbar":
            save(
                selection_dx=max(-1024, min(1024, int(f["dx"]))),
                selection_dy=max(-1024, min(1024, int(f["dy"]))),
            )
        elif kind == "effects":
            import re

            if f["format"] not in ("png", "jpg", "jpeg", "webp"):
                raise ValueError("图片格式不支持")
            if not all(
                re.fullmatch("#[0-9a-fA-F]{6}", f[k])
                for k in ("annotationColor", "fillColor")
            ):
                raise ValueError("颜色格式示例 #ed3d37")
            save(
                annotationStyle=cfg.get("annotationStyle", {})
                | {k: f[k] for k in ("annotationColor", "fillColor")}
                | {
                    k: int(f[k]) for k in ("strokeWidth", "fontSize", "mosaicBlockSize")
                },
                screenshotEffects=cfg.get("screenshotEffects", {})
                | {k: int(f[k]) for k in ("cornerRadius", "shadowSize")},
                imageExport=cfg.get("imageExport", {})
                | {k: f[k] for k in ("directory", "format")},
            )
        elif kind == "visionask":
            import capture_api

            path = host.image
            if not path:
                raise ValueError("请重新打开图片")
            host.start(
                lambda: dict(
                    draft=f["question"],
                    original=f["question"],
                    result=capture_api.analyze(path, f["question"], ident),
                    status="图片分析完成",
                ),
                "正在分析…",
            )
            return
        if kind in ("edit", "create"):
            store = ServiceStore()
            if kind == "edit":
                item = store.load(ident)
            else:
                purpose, k = ident.split(":", 1)
                item = dict(id=uuid.uuid4().hex, kind=k, purpose=purpose, token="")
            if (
                kind == "edit"
                and item["endpoint"] != f["endpoint"]
                and item["token"]
                and not f["token"]
            ):
                raise ValueError("更换服务地址时请重新填写 API Key")
            options = json.loads(f["options"])
            if not isinstance(options, dict):
                raise ValueError("参数应为 JSON 对象")
            item.update(
                name=f["name"],
                model=f["model"],
                endpoint=f["endpoint"],
                token=f["token"] or item["token"],
                options=options,
            )
            if action == "check":
                from services_ui import validate
                import sys

                validate(item)
                payload = json.dumps(
                    dict(config=item, purpose=item.get("purpose", "translation"))
                )
                host.start(
                    lambda: dict(
                        status=host.run(
                            [
                                sys.executable,
                                Path(__file__).with_name("services_ui.py"),
                                "--check",
                            ],
                            payload,
                            timeout=50,
                        )
                    ),
                    "正在测试服务…",
                )
                return
            store.put(item)
            page = item.get("purpose", "translation")
        elif kind == "pluginsettings":
            shared, local = json.loads(f["shared"]), json.loads(f["local"])
            if not isinstance(shared, dict) or not isinstance(local, dict):
                raise ValueError("需要 JSON 对象")
            PluginCatalog().save_settings(*json.loads(ident), shared, local)
            page = "plugins"
        elif kind == "voiceout":
            from speech_service import SpeechStore

            store = SpeechStore()
            item = next(iter(store.list()), {})
            store.save(item.get("id"), "本地朗读", f["voice"], int(f["speed"]), True)
        elif kind in ("webdav", "anki", "eudic"):
            file = translate.CONFIG / (kind + ".json")
            previous = json.loads(file.read_text()) if file.exists() else {}
            for secret in ("key", "password", "token"):
                if secret in f and not f[secret]:
                    if previous.get(secret) and any(
                        f.get(k) != previous.get(k) for k in ("url", "endpoint")
                    ):
                        raise ValueError("更换服务地址时请重新填写密钥")
                    f[secret] = previous.get(secret, "")
            if kind == "webdav":
                from webdav_backup import WebDAV

                WebDAV(**f)
            atomic_write(file, json.dumps(f).encode())
        elif kind == "selectionfilter":
            save(selection_apps=[i.strip() for i in f["apps"].split(",") if i.strip()])
        elif kind == "network":
            address = f["proxy_url"].strip()
            if address or cfg.get("proxy_mode") == "manual":
                from network import opener
                opener(config={"proxy_mode": "manual", "proxy_url": address})
            save(proxy_url=address)
        elif kind == "voice":
            save(
                voice_target=f.get("voice_target", "zh-CN"),
                voice_endpoint=f.get("voice_endpoint", ""),
                voice_model=f.get("voice_model", ""),
                voice_api_key=f.get("voice_api_key", "")
                or (
                    cfg.get("voice_api_key", "")
                    if f.get("voice_endpoint", "") == cfg.get("voice_endpoint", "")
                    else ""
                ),
                microphone=f.get("microphone", ""),
                voice_language=f.get("voice_language", "auto") or "auto",
                seconds=max(1, min(60, int(f["seconds"]))),
                whisper_path=f["whisper_path"],
            )
        elif kind == "ocrlang":
            save(ocr_language=f["ocr_language"], paddle_language=f["paddle_language"])
        elif kind == "pair":
            from profile_options import bindings, action_name

            pair = [f["primary"].strip(), f["fallback"].strip()]
            code = action_name(*pair)
            labels = bindings({"language_pairs": [pair]})
            if code not in labels:
                raise ValueError("请填写两个不同的有效语言代码")
            host.keys.register(code, labels[code])
            pairs = cfg.get("language_pairs", [])
            if pair not in pairs:
                save(language_pairs=pairs + [pair])
            page = "key:" + code
        elif kind == "key":
            host.keys.bind(ident, f["shortcut"])
            page = "keys"
        elif kind == "retention":
            host.store.set_enabled(host.store.enabled(), int(f["limit"]))
    if kind in ("typography", "general"):
        host.send(**presentation())
    host.send(**sections(host, page), status=msg)


def reading(command):
    key, _, value = command.partition(":")
    cfg = translate.prefs()
    if key in ("source_size", "result_size"):
        current = cfg.get(key, 16 if key == "source_size" else 18)
        save(**{key: min(36, max(12, current + int(value)))})
    elif key in ("source_font", "result_font") and len(value) <= 120:
        save(**{key: value})
    elif key == "mode" and value in ("system", "dark", "light"):
        save(desktop_mode=value)
    elif key == "login":
        desktop_login.toggle()
    elif key == "tray_close":
        save(**{key: not cfg.get(key, key == "tray_close")})
    return presentation()
