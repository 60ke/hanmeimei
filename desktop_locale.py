"""Interface captions shared by GPUI and the original desktop."""
import os
EN = dict(row.split('|',1) for row in """
英文词典 ECDICT|English dictionary (ECDICT)
下载词库|Download dictionary
词库已安装|Dictionary installed
传统机器翻译|Machine translation
大模型翻译|Large model translation
常规设置|General
热键设置|Hotkeys
功能设置|Features
服务设置|Services
更多设置|More
划词助手|Selection Assistant
截图|Screenshots
截图设置|Screenshot Settings
翻译|Translation
术语库|Glossary
识别|OCR
语音输入|Voice Input
语音|Speech
生词本|Wordbooks
历史记录|History
插件管理|Plugins
已安装插件|Installed Plugins
未安装插件|No plugins installed
安装插件以添加更多翻译和识别服务。|Install a plugin to add more translation and recognition services.
权限|Permissions
网络|Network
导入导出|Import & Export
关于|About
设置 — 韩梅梅|Settings — 韩梅梅
翻译 — 韩梅梅|Translate — 韩梅梅
应用语言|Application language
应用主题|Application theme
启用的语言|Enabled languages
设置语言|Edit Languages
语言和地区|Language and region
语言代码|Language code
语言|Languages
添加语言|Add language
移除|Remove
外观|Appearance
自动|Auto
浅色|Light
深色|Dark
跟随系统|Follow system
强调色|Accent color
琥珀色|Amber
蓝色|Blue
绿色|Green
玫红|Rose
紫色|Purple
石色|Stone
青色|Cyan
品红|Fuchsia
应用字体|Application font
系统默认|System default
更小|Smaller
更大|Larger
标准|Standard
文字字号|Font size
字体大小|Font size
启动与更新|Startup & Updates
开机自启动|Launch at login
启动时打开设置|Open settings on startup
单击托盘图标时|Tray icon click action
打开设置|Open settings
复制|Copy
自动复制结果|Automatically copy results
启用划词助手|Enable selection assistant
启用所有快捷键|Enable all shortcuts
在全屏应用中禁用快捷键|Disable shortcuts in fullscreen apps
注册快捷键|Register shortcut
清空|Clear
输入翻译|Input translation
输入框快捷转译|Input box quick translation
划词翻译|Selection translation
划词翻译并复制|Translate and copy selection
划词翻译并替换|Translate and replace selection
划词朗读|Read selection aloud
选区截图|Capture area
截图并复制|Screenshot and copy
截图识别|Screenshot OCR
截图翻译|Screenshot translation
原图翻译|In-image translation
识别二维码和条形码|Read QR codes and barcodes
截图识别并复制|Screenshot OCR and copy
截图翻译并复制|Screenshot translation and copy
文档文本翻译|Translate document
拼接滚动截图|Scrolling screenshot
编辑术语库|Edit glossary
扩展动作设置|Action settings
退出|Quit
输入待翻译文本|Enter text to translate
粘贴|Paste
粘贴并翻译|Paste and translate
复制译文|Copy translation
复制原文|Copy source
删除换行|Remove line breaks
源语言|Source language
目标语言|Target language
默认目标语言|Default target language
备用目标语言|Fallback language
翻译选项|Translation options
译文|Translation
原文|Source text
结果|Result
类型|Type
时间|Time
全部记录|All records
记录设置|Record settings
清空历史记录|Clear history
加入生词本|Save to wordbook
删除所选|Delete selected
搜索原文或译文|Search source or translation
添加术语|Add term
编辑|Edit
删除|Delete
使用术语库|Use glossary
导入 CSV|Import CSV
导出 CSV|Export CSV
原词|Source term
译词|Preferred translation
选区|Selection
显示十字参考线|Show crosshair guides
显示放大镜|Show magnifier
显示选区像素尺寸|Show selection dimensions
显示选区控制点|Show selection handles
显示提示信息|Show hints
显示圆角、阴影设置|Show corner and shadow controls
窗口识别|Window detection
自定义截图工具条|Customize the screenshot toolbar
选区效果|Selection effects
颜色格式|Color format
文字|Text
矩形|Rectangle
椭圆|Ellipse
线条|Line
箭头|Arrow
画笔|Pen
高亮|Highlight
数字标注|Number
马赛克|Mosaic
裁剪|Crop
撤销|Undo
重做|Redo
滚动截图|Scrolling screenshot
识别文字|Recognize text
翻译全文|Translate all
贴图|Pin
保存图片|Save image
复制图片|Copy image
原图|Original image
译图|Translated image
显示文字层|Show text layer
更多|More
关闭|Close
浏览|Browse
恢复默认|Restore defaults
保存截图历史|Save screenshots
添加识别服务|Add OCR Service
添加语音服务|Add Speech Service
添加生词本服务|Add Wordbook Service
语音模型|Speech model
识别语言|Recognition language
默认识别语言|Default recognition language
识别服务|OCR service
翻译服务|Translation service
测试本地识别|Test local OCR
自动智能删除换行|Auto remove line breaks
自动复制识别结果|Automatically copy OCR results
显示结果面板|Show result panel
行为|Behavior
麦克风|Microphone
服务地址|Service address
模型名称|Model name
粘贴上屏|Speech output
复制到剪贴板|Copy to clipboard
插入原输入框|Insert in focused field
显示结果|Show result
启用|Enable
试听|Preview
停止|Stop
朗读输出|Speech output
翻译并复制|Translate and copy
翻译并替换|Translate and replace
朗读|Read aloud
工具栏布局|Toolbar layout
基础设置|Basic settings
排列方向|Layout direction
水平排列|Horizontal
垂直排列|Vertical
操作显示方式|Action appearance
图标+文字|Icon and text
正值向右移动，负值向左移动。|Positive moves right, negative moves left.
正值向下移动，负值向上移动。|Positive moves down, negative moves up.
横向|Horizontal
纵向|Vertical
添加|Add
添加应用|Add app
安装插件|Install Plugins
重新加载|Reload
下载插件|Download Plugins
插件开发指南|Plugin Development Guide
配置|Configure
全部|All
系统权限|System permissions
重新检查|Check Again
代理类型|Proxy type
系统代理|System proxy
直接连接|Direct connection
手动代理|Manual proxy
代理认证|Proxy authentication
代理地址|Proxy address
代理用户名|Proxy username
代理密码|Proxy password
代理|Proxy
认证|Authentication
基础配置|Base configuration
安装的插件|Installed plugins
导入文件|Import file
导出到文件|Export to file
浏览备份|Browse backups
立即备份|Back up now
应用信息|Application info
对照版本|Reference version
应用|Application
Linux 桌面独立版|Standalone Linux edition
开源许可|Open source license
开源库与致谢|Libraries and acknowledgments
访问参考项目|Visit reference project
桌面翻译、截图识别与语音输入工具|Desktop translation, OCR and dictation
开源库|Open Source Libraries
官方网站|Official Website
建议与反馈|Suggestions and Feedback
隐私政策|Privacy Policy
用户协议|User Agreement
快速入门|Quick Start
检查更新|Check for Updates
取消|Cancel
确定|OK
保存|Save
工具|Tools
新建服务|New service
管理在线服务|Manage online services
管理在线翻译服务|Manage online translation services
添加翻译服务|Add Translation Service
已保存服务|Saved services
服务类型|Provider
服务名称|Service name
测试连接|Test connection
中文|Simplified Chinese
繁體中文|Traditional Chinese
英语|English
日语|Japanese
韩语|Korean
德语|German
法语|French
西班牙语|Spanish
意大利语|Italian
葡萄牙语|Portuguese
俄语|Russian
乌克兰语|Ukrainian
阿拉伯语|Arabic
越南语|Vietnamese
泰语|Thai
印尼语|Indonesian
荷兰语|Dutch
""".strip().splitlines())

from pathlib import Path
import json

LOCALES = [("跟随系统","system"),("English","en"),("简体中文","zh"),("繁體中文","zh-TW"),
           ("日本語","ja"),("한국어","ko"),("Deutsch","de"),("Français","fr"),
           ("Español","es"),("Italiano","it"),("Português (Brasil)","pt-BR"),
           ("Português (Portugal)","pt-PT"),("Русский","ru"),("Українська","uk"),("Tiếng Việt","vi")]
EN.update({"通知与隐私":"Notifications & Privacy","自动复制后发送系统通知":"Notify after automatic copy","使用区域":"Usage Region","中国大陆":"Mainland China","其他地区":"Other Regions"})
EN.update({'翻译设置': 'Translation Settings', '翻译术语库': 'Translation Glossary', '识别设置': 'OCR Settings', '语音服务': 'Speech Services', '生词本服务': 'Wordbook Services', '权限管理': 'Permission Management', '网络设置': 'Network Settings'})
EN.update({'编辑': 'Edit', '删除': 'Delete', '添加插件翻译服务': 'Add Plugin Translation Service', '添加翻译服务': 'Add Translation Service', '启用': 'Enabled', '添加插件识别服务': 'Add Plugin OCR Service', '添加识别服务': 'Add OCR Service', '添加插件语音服务': 'Add Plugin Speech Service', '添加语音服务': 'Add Speech Service', '尚未配置生词本服务。': 'No wordbook services configured.', '添加内置服务或插件服务，即可开始使用。': 'Add a built-in or plugin service to get started.', '添加插件生词本服务': 'Add Plugin Wordbook Service', '添加生词本服务': 'Add Wordbook Service'})
CAPTIONS=json.loads(Path(__file__).with_name("ui_captions.json").read_text())
from languages import CATALOG
EN.update({zh:name for _,zh,name in CATALOG})
EN.update({"翻译服务":"Translation Services","识别服务":"OCR Services","服务顺序":"Service order","调用选项":"Routing options",
           "本地生词":"Local vocabulary","本地中英模型":"Local Chinese–English model","MyMemory（在线）":"MyMemory (online)",
           "在翻译窗口显示":"Show in translation window","已在翻译窗口隐藏":"Hidden from translation window"})
EN.update({"行为":"Behavior","输入":"Input","选区":"Selection","其他动作":"Other actions","已注册":"Registered",
           "未注册":"Not registered","已禁用":"Disabled","请按快捷键":"Press a shortcut","启用/禁用所有快捷键":"Enable or Disable All Shortcuts",
           "启用/禁用划词助手":"Enable or Disable Selection Assistant","暂无历史记录。":"No history records.",
           "保存的翻译和其他活动记录将显示在这里。":"Saved translations and other activity will appear here.",
           "搜索历史记录":"Search history","没有匹配的历史记录。":"No matching history records."})
EN.update({"当活动窗口全屏时暂停触发常规快捷键。":"Pause ordinary shortcuts while the active window is fullscreen."})
EN.update({"历史记录设置":"History Settings","记录以下活动":"Record History For","存储":"Storage",
           "最大记录数":"Maximum records","超过上限时自动删除最旧的历史记录。":"The oldest records are removed when the limit is exceeded.",
           "可将相关截图保存在本机。":"Associated images can be saved on this device."})
EN.update({"搜索语言":"Search languages","添加":"Add"})
def render(value,language):
    return value if language=="zh" else CAPTIONS.get(language,{}).get(value,EN.get(value,value))
KNOWN={key:{key,value,*(captions.get(key) for captions in CAPTIONS.values())} for key,value in EN.items()}

def current_language(cfg):
    selected=cfg.get("ui_language","system")
    if selected in {code for _,code in LOCALES if code!="system"}:return selected
    locale=os.environ.get("LANGUAGE") or os.environ.get("LC_MESSAGES") or os.environ.get("LANG","")
    tag=locale.split(":")[0].split(".")[0].replace("_","-").lower()
    if tag.startswith(("zh-tw","zh-hk","zh-hant")):return "zh-TW"
    if tag.startswith("pt"):return "pt-BR" if tag.startswith("pt-br") else "pt-PT"
    base=tag.split("-")[0]
    return base if base in {code for _,code in LOCALES} else "en"


EN.update({"历史":"History","生词本":"Vocabulary","主题":"Themes","工具":"Tools","自动中英":"Auto EN/ZH","已配置服务":"Configured services","混元翻译 · 本地":"Hy-MT · Local","高级设置":"Advanced settings","翻译并复制":"Translate and copy","粘贴翻译":"Paste & translate","合并换行":"Join lines","返回翻译":"Back to translation","清空":"Clear","收藏":"Save","发送":"Send","朗读":"Speak","复制":"Copy","自动检测":"Auto-detect","图片翻译":"Image translation","截图翻译":"Screen translation","翻译完成":"Translated","翻译中…":"Translating…","划词助手 · 开":"Selection · On","划词助手 · 关":"Selection · Off","界面语言":"Language","翻译与输入":"Translation & input","阅读与扩展":"Reading & extensions","数据与设备":"Data & devices","账号与偏好":"Accounts & preferences","窗口与启动":"Window & startup","文本与行为":"Text & behavior","全局快捷键":"Shortcuts","原图":"Original","译图":"Translated","截图工具栏":"Screenshot toolbar","显示原文":"Show source","恢复默认":"Reset","翻译 ↵":"Translate ↵","翻译":"Translate","文本翻译":"Text translation","取消":"Cancel","译文":"Translation"})
EN.update({
    "设置": "Settings", "微软翻译": "Microsoft Translator", "Google 翻译": "Google Translate",
    "默认翻译服务": "Default translator", "网络代理": "Proxy", "跟随系统": "System",
    "手动代理": "Manual proxy", "代理地址": "Proxy URL", "保存地址": "Save URL",
    "结束录音": "Stop recording", "界面主题": "Theme", "自定义翻译服务": "Custom services",
    "在线翻译会将原文发送至所选服务。网络连接可在代理设置中调整。": "Online translation sends your text to the selected provider. Use Proxy to adjust the connection.",
    "微软和 Google 翻译共用此设置。先输入代理地址，再点「手动代理」启用，例如 http://127.0.0.1:7890。": "Microsoft and Google use this proxy. Enter a URL such as http://127.0.0.1:7890 and choose Manual proxy.",
})
def captions(cfg):
    lang=current_language(cfg) if "ui_language" in cfg else "zh"
    if lang=="zh":
        return {}
    return {**EN,**CAPTIONS.get(lang,{})}
