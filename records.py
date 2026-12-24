"""RecordStore.add(source, result, kind='translation', vocabulary=False) persists a result.
RecordsPage(store, vocabulary=False) embeds in Settings; RecordsDialog wraps it for standalone use.
Use a new RecordStore in each worker process; methods use short, scoped transactions.
"""
import os
import sqlite3
from contextlib import contextmanager
from pathlib import Path


KINDS = {
    'input-translation':'输入翻译', 'selection-translation':'划词翻译',
    'screenshot-translation':'截图翻译', 'image-translation':'原图翻译',
    'screenshot-recognition':'截图识别', 'screenshot':'截图', 'pin':'贴图', 'voice':'语音输入',
}
ALIASES = {'translation':'input-translation', 'ocr':'screenshot-recognition'}
DEFAULTS = {key:key not in ('screenshot-recognition','screenshot','pin') for key in KINDS}
DEFAULT_LIMIT = 1000


class RecordStore:
    def __init__(self, directory=None):
        folder = Path(directory or Path(os.environ.get('XDG_DATA_HOME', Path.home()/'.local/share'))/'manggo-replica')
        folder.mkdir(parents=True, exist_ok=True, mode=0o700)
        self.path = folder/'records.sqlite3'
        with self.connection() as db:
            db.executescript("""
                CREATE TABLE IF NOT EXISTS entries (
                    id INTEGER PRIMARY KEY, vocabulary INTEGER NOT NULL,
                    kind TEXT NOT NULL, source TEXT NOT NULL, result TEXT NOT NULL,
                    time TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
                CREATE TABLE IF NOT EXISTS images (entry_id INTEGER PRIMARY KEY, png BLOB NOT NULL);
                CREATE TABLE IF NOT EXISTS original_history_meta(entry_id INTEGER PRIMARY KEY,original_id TEXT NOT NULL,
                    source_language TEXT NOT NULL,target_language TEXT NOT NULL,metadata TEXT NOT NULL,created_at INTEGER NOT NULL);
                CREATE TRIGGER IF NOT EXISTS purge_original_meta AFTER DELETE ON entries
                    BEGIN DELETE FROM original_history_meta WHERE entry_id=OLD.id; END;
                CREATE TRIGGER IF NOT EXISTS purge_image AFTER DELETE ON entries BEGIN DELETE FROM images WHERE entry_id=OLD.id; END;
                CREATE UNIQUE INDEX IF NOT EXISTS saved_words
                    ON entries(source,result) WHERE vocabulary=1;
                CREATE TABLE IF NOT EXISTS retention (id INTEGER PRIMARY KEY CHECK(id=1), maximum INTEGER NOT NULL);
                CREATE TABLE IF NOT EXISTS options (kind TEXT PRIMARY KEY, enabled INTEGER NOT NULL);
            """)
            for old,new in ALIASES.items():
                db.execute('UPDATE entries SET kind=? WHERE kind=?',(new,old))
                db.execute('INSERT OR IGNORE INTO options SELECT ?,enabled FROM options WHERE kind=?',(new,old))
                db.execute('DELETE FROM options WHERE kind=?',(old,))
            self._prune(db)

    @contextmanager
    def connection(self):
        db = sqlite3.connect(self.path, timeout=8)
        try:
            with db:
                yield db
        finally:
            db.close()

    def enabled(self):
        with self.connection() as db:
            overrides = dict(db.execute('SELECT kind, enabled FROM options'))
        return {kind: bool(overrides.get(kind, DEFAULTS[kind])) for kind in KINDS}

    def set_enabled(self, options, max_entries=None):
        with self.connection() as db:
            db.executemany('INSERT OR REPLACE INTO options VALUES (?,?)',
                           [(ALIASES.get(k,k),v) for k,v in options.items()])
            if max_entries is not None:
                if type(max_entries) is not int or max_entries<1:
                    raise ValueError('历史条数必须为正整数')
                db.execute('INSERT OR REPLACE INTO retention VALUES(1,?)',(max_entries,))
                self._prune(db)

    def _prune(self,db):
        db.execute('''DELETE FROM entries WHERE vocabulary=0 AND id<=(
            SELECT id FROM entries WHERE vocabulary=0 ORDER BY id DESC LIMIT 1 OFFSET
            COALESCE((SELECT maximum FROM retention WHERE id=1),?))''',(DEFAULT_LIMIT,))

    def max_entries(self):
        with self.connection() as db:
            row=db.execute('SELECT maximum FROM retention WHERE id=1').fetchone()
        return row[0] if row else DEFAULT_LIMIT

    def add(self, source, result, kind='input-translation', vocabulary=False):
        kind=ALIASES.get(kind,kind)
        if kind not in KINDS:
            raise ValueError('Unknown record type')
        if not (source.strip() or result.strip()):
            return
        with self.connection() as db:
            db.execute("""INSERT OR IGNORE INTO entries(vocabulary,kind,source,result)
                       SELECT ?,?,?,? WHERE ? OR COALESCE((SELECT enabled FROM options WHERE kind=?),?)""",
                       (vocabulary,kind,source,result,vocabulary,kind,DEFAULTS[kind]))
            if not vocabulary:self._prune(db)

    def add_image(self, image, kind):
        if kind not in ('screenshot','pin'):raise ValueError('无效的图像记录类别')
        if not self.enabled()[kind]:return
        if hasattr(image,'isNull'):
            from PyQt6.QtCore import QBuffer,QIODevice
            if image.isNull():raise ValueError('截图已失效')
            buffer=QBuffer();buffer.open(QIODevice.OpenModeFlag.WriteOnly)
            if not image.save(buffer,'PNG'):raise OSError('无法保存截图记录')
            width,height,png=image.width(),image.height(),bytes(buffer.data())
        else:
            import io
            from PIL import Image
            buffer=io.BytesIO()
            with Image.open(image) as src:
                width,height=src.size
                src.save(buffer,'PNG')
            png=buffer.getvalue()
        with self.connection() as db:
            row=db.execute("""INSERT INTO entries(vocabulary,kind,source,result)
                SELECT 0,?,'',? WHERE COALESCE((SELECT enabled FROM options WHERE kind=?),0)""",
                (kind,f'{width} × {height}',kind))
            if row.rowcount:
                db.execute('INSERT INTO images VALUES(?,?)',(row.lastrowid,png))
                self._prune(db)

    def image(self,ident):
        with self.connection() as db:
            row=db.execute('SELECT png FROM images WHERE entry_id=?',(ident,)).fetchone()
            return row[0] if row else None

    def rows(self, vocabulary=False, kind='', query=''):
        kind=ALIASES.get(kind,kind)
        with self.connection() as db:
            return db.execute("""SELECT id,kind,source,result,datetime(time,'localtime') FROM entries
                WHERE vocabulary=? AND (?='' OR kind=?) AND
                (instr(lower(source),lower(?))>0 OR instr(lower(result),lower(?))>0 OR ?='')
                ORDER BY id DESC""", (vocabulary,kind,kind,query,query,query)).fetchall()

    def remove(self, vocabulary, record_id=None):
        with self.connection() as db:
            db.execute('DELETE FROM entries WHERE vocabulary=? AND (? IS NULL OR id=?)',
                       (vocabulary,record_id,record_id))

def __getattr__(name):
    if name in ('RecordsPage', 'RecordsDialog'):
        import legacy_records
        return getattr(legacy_records, name)
    raise AttributeError(name)
