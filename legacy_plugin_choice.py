"""Qt compatibility widgets. Data services stay usable without Qt."""
from plugin_choice import *
from PyQt6.QtCore import QSignalBlocker

def populate_plugin_choices(settings):
    combo = settings.engine
    current = settings.preferences().get('engine', 'local')
    with QSignalBlocker(combo):
        for i in reversed(range(combo.count())):
            if str(combo.itemData(i)).startswith(PREFIX):
                combo.removeItem(i)
        for manifest in PluginCatalog().list():
            for service in manifest['services']:
                if service['kind'] == 'translation':
                    name = service.get('displayName') or service['id']
                    combo.addItem(f"{manifest['name']} · {name}", engine_id(manifest['id'], service['id']))
        if isinstance(current,str) and current.startswith(PREFIX) and combo.findData(current)<0:
            combo.addItem('已卸载的插件服务',current)
        combo.setCurrentIndex(max(0,combo.findData(current)))

def populate_service_choices(combo,kind,current):
    with QSignalBlocker(combo):
        wanted=current or combo.currentData()
        for index in reversed(range(combo.count())):
            if str(combo.itemData(index)).startswith(PREFIX):combo.removeItem(index)
        for name,identifier in plugin_services(kind):combo.addItem(name,identifier)
        if isinstance(wanted,str) and wanted.startswith(PREFIX) and combo.findData(wanted)<0:
            combo.addItem('已卸载的插件服务',wanted)
        index=combo.findData(wanted)
        if index>=0:combo.setCurrentIndex(index)
