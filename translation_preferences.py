"""Translation options shared by the desktop form and CLI."""
import re

def preprocess(text, settings):
    if settings.get("split_underscore"):
        text = re.sub(r'(?<=\w)_(?=\w)', ' ', text)
    if settings.get("split_hyphen"):
        text = re.sub(r'(?<=[A-Za-z])-(?=[A-Za-z])', ' ', text)
    if settings.get("split_lower_camel", settings.get("split_camel", False)):
        text = re.sub(r'(?<=[a-z])(?=[A-Z])', ' ', text)
    if settings.get("split_upper_camel", settings.get("split_camel", False)):
        text = re.sub(r'(?<=[A-Z])(?=[A-Z][a-z])', ' ', text)
    if settings.get("join_lines"):
        text = re.sub(r'(?<!\n)\n(?!\n)', ' ', text)
    return text

def __getattr__(name):
    if name in ('populate',):
        import legacy_translation_preferences
        return getattr(legacy_translation_preferences, name)
    raise AttributeError(name)
