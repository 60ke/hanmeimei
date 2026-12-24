"""Edit the language list shared by the translation UI and language detection."""
from languages import DEFAULT_CODES,ENGLISH,LANGUAGES,REFERENCE_TAGS

NAMES={code:label for label,code in LANGUAGES if code!="auto"}

def caption(code,lang):
    if lang=="zh":return NAMES[code]
    if lang=="en":return ENGLISH[code]
    from ui_locale import CAPTIONS
    return CAPTIONS.get(lang,{}).get(NAMES[code],ENGLISH[code])

def enabled_codes(cfg):
    codes=cfg.get("enabled_languages")
    if not isinstance(codes,list):
        codes=list(DEFAULT_CODES)
        for key in ("source","target","secondary_target"):
            if cfg.get(key) in NAMES:codes.append(cfg[key])
    return list(dict.fromkeys(code for code in codes if isinstance(code,str) and code in NAMES)) or list(DEFAULT_CODES)

def __getattr__(name):
    if name in ('populate_box', 'LanguageTable', 'AddLanguages', 'LanguageDialog', 'edit_languages'):
        import legacy_language_options
        return getattr(legacy_language_options, name)
    raise AttributeError(name)
