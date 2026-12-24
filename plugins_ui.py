"""Native .mplugin package catalog. PluginsPage() embeds in settings.
Package metadata follows https://github.com/Pylogmon/manggo-plugin . Installing stores
the original bundle locally. Each configured service runs in an isolated worker process.
"""
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import sqlite3
import stat
import zipfile
from contextlib import closing


GUIDE = Path(__file__).resolve().with_name('PLUGIN_SDK.md')
CATALOG = 'https://github.com/topics/manggo-plugin'
KINDS = {'translation':'翻译','ocr':'识别','speech':'语音','wordbook':'生词本','action':'划词动作'}
MAX_SIZE = 128 * 1024**2


def safe_name(name):
    path = PurePosixPath(name)
    return bool(name) and not path.is_absolute() and '..' not in path.parts and '\\' not in name


CAPABILITIES={'runtime.info','runtime.log','service.validate','service.errors','config.shared','translation.context','translation.structured','translation.pronunciationAudio','translation.glossary','sqlite','desktop.openURI','desktop.openPath','desktop.reveal'}
def check_requirements(requirements):
    from packaging.version import Version
    if not isinstance(requirements,dict):raise ValueError('插件兼容性要求无效')
    if requirements.get('platforms') and 'linux' not in requirements['platforms']:
        raise ValueError('插件不支持 Linux')
    if requirements.get('minAppVersion') and Version(requirements['minAppVersion'])>Version('1.3.11'):
        raise ValueError('插件要求更新版本的应用')
    missing=set(requirements.get('capabilities',[]))-CAPABILITIES
    if missing:raise ValueError('缺少插件要求的能力：'+', '.join(sorted(missing)))

def inspect_package(data, suffix=None):
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        files = set()
        members = archive.infolist()
        if len(members)>8192 or sum(i.file_size for i in members)>MAX_SIZE:
            raise ValueError('插件包展开后过大')
        for item in members:
            if not safe_name(item.filename) or stat.S_ISLNK(item.external_attr >> 16):
                raise ValueError('插件包包含无效路径')
            if item.is_dir():
                continue
            if item.filename in files:
                raise ValueError('插件包包含重复文件')
            files.add(item.filename)
        if 'info.json' in files and suffix in ('.bobplugin','.potext'):
            from plugin_legacy import manifest
            try:m=manifest(json.loads(archive.read('info.json')),'bob' if suffix=='.bobplugin' else 'pot')
            except (KeyError,TypeError,AttributeError) as exc:raise ValueError('Bob/Pot 插件清单结构无效') from exc
        elif 'manggo.plugin.json' in files and suffix in (None,'.mplugin'):
            m=json.loads(archive.read('manggo.plugin.json'))
            if '_packageDialect' in m:raise ValueError('保留的清单字段')
        else:raise ValueError('插件包缺少对应清单')
        if not isinstance(m,dict) or m.get('manifestVersion')!=1:
            raise ValueError('不支持的清单版本')
        for field in ('id','name','version'):
            if not isinstance(m.get(field),str) or not m[field].strip():
                raise ValueError('缺少插件字段 '+field)
        check_requirements(m.get('requires',{}))
        rt=m.get('runtime')
        if not isinstance(rt,dict) or rt.get('api')!='manggo.plugin.v1' or rt.get('kind') not in ('bun','moejs'):
            raise ValueError('不支持的插件运行时声明')
        if rt.get('main') not in files:
            raise ValueError('插件包缺少入口脚本')
        services=m.get('services')
        if not isinstance(services,list) or not services:
            raise ValueError('未声明服务')
        ids=set()
        for service in services:
            if not isinstance(service,dict) or service.get('kind') not in KINDS:
                raise ValueError('无效的服务声明')
            for key in ('id','entry'):
                if not isinstance(service.get(key),str) or not service[key]:
                    raise ValueError('缺少服务字段 '+key)
            if service['id'] in ids or service.get('main',rt['main']) not in files:
                raise ValueError('服务 ID 重复或缺少服务入口文件')
            ids.add(service['id'])
        if archive.testzip() is not None:
            raise ValueError('插件文件校验失败')
        return m


class PluginCatalog:
    def __init__(self,directory=None):
        self.root=Path(directory or Path(os.environ.get('XDG_DATA_HOME',Path.home()/'.local/share'))/'manggo-replica')
        self.root.mkdir(mode=0o700,parents=True,exist_ok=True)
        self.path=self.root/'plugins.sqlite3'
        with closing(sqlite3.connect(self.path)) as db, db:
            db.execute('CREATE TABLE IF NOT EXISTS packages(id TEXT PRIMARY KEY, manifest TEXT, digest TEXT, bundle BLOB)')

    def install(self,path,replace=False):
        path=Path(path)
        if path.suffix.lower() not in ('.mplugin','.potext','.bobplugin') or path.stat().st_size>MAX_SIZE:
            raise ValueError('请选择不超过 128 MiB 的 Manggo、Bob 或 Pot 插件')
        data=path.read_bytes()
        manifest=inspect_package(data,path.suffix.lower())
        with closing(sqlite3.connect(self.path)) as db, db:
            sql='INSERT OR REPLACE' if replace else 'INSERT'
            try:
                db.execute(sql+' INTO packages VALUES(?,?,?,?)',
                           (manifest['id'],json.dumps(manifest),hashlib.sha256(data).hexdigest(),data))
            except sqlite3.IntegrityError as error:
                raise FileExistsError(manifest['id']) from error
        return manifest

    def metadata(self,ident):
        with closing(sqlite3.connect(self.path)) as db:
            row=db.execute('SELECT manifest,digest FROM packages WHERE id=?',(ident,)).fetchone()
        if not row:raise ValueError('此插件已卸载')
        return dict(json.loads(row[0]),digest=row[1])

    def config_db(self):
        path=self.root/'plugin-config.sqlite3'
        fd=os.open(path,os.O_CREAT|os.O_RDWR,0o600)
        os.close(fd)
        db=sqlite3.connect(path)
        db.execute('CREATE TABLE IF NOT EXISTS settings(plugin TEXT, service TEXT, data TEXT NOT NULL, PRIMARY KEY(plugin,service))')
        return db

    def settings(self,plugin,service):
        with closing(self.config_db()) as db:
            values={key:json.loads(value) for key,value in db.execute(
                'SELECT service,data FROM settings WHERE plugin=? AND service IN (?,?)',(plugin,'',service))}
        return values.get('',{}),values.get(service,{})

    def save_settings(self,plugin,service,shared,local):
        with closing(self.config_db()) as db,db:
            db.executemany('INSERT OR REPLACE INTO settings VALUES(?,?,?)',
                [(plugin,key,json.dumps(value)) for key,value in (('',shared),(service,local))])

    def list(self):
        with closing(sqlite3.connect(self.path)) as db:
            return [json.loads(row[0]) for row in db.execute('SELECT manifest FROM packages ORDER BY id')]

    def remove(self,ident):
        with closing(sqlite3.connect(self.path)) as db, db:
            db.execute('DELETE FROM packages WHERE id=?',(ident,))
        with closing(self.config_db()) as db,db:
            db.execute('DELETE FROM settings WHERE plugin=?',(ident,))

_widget_names=('QProcess', 'Qt', 'QUrl', 'QDesktopServices', 'QComboBox', 'QDialog', 'QFileDialog', 'QHBoxLayout', 'QLabel', 'QMessageBox', 'QPlainTextEdit', 'QPushButton', 'QTreeWidget', 'QTreeWidgetItem', 'QVBoxLayout', 'QWidget', 'QStyle', 'PluginsPage', 'PluginTranslationDialog')
__all__=[key for key in globals() if not key.startswith('_')]+list(_widget_names)
def __getattr__(name):
    if name in _widget_names:
        import legacy_plugins_ui
        return getattr(legacy_plugins_ui, name)
    raise AttributeError(name)
