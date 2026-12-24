"""Local eSpeak NG voice services. SpeechPage(directory=None) embeds in the settings tree.
CLI: speech_service.py --speak (UTF-8 text via stdin), or --wav PATH --voice ID --rate WPM.
Each synthesis runs in its own short-lived worker because the native library is process-global.
"""
import array
import ctypes as C
import ctypes.util
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import wave
from contextlib import closing,contextmanager



class Voice(C.Structure):
    _fields_=[('name',C.c_char_p),('languages',C.c_char_p),('identifier',C.c_char_p),
              ('gender',C.c_ubyte),('age',C.c_ubyte),('variant',C.c_ubyte),
              ('reserved',C.c_ubyte),('score',C.c_int),('spare',C.c_void_p)]


def init_library():
    name=ctypes.util.find_library('espeak-ng')
    if not name:raise RuntimeError('缺少 libespeak-ng')
    lib=C.CDLL(name)
    lib.espeak_Initialize.argtypes=[C.c_int,C.c_int,C.c_char_p,C.c_int]
    rate=lib.espeak_Initialize(2,0,None,0)
    if rate<=0:raise RuntimeError('eSpeak NG 初始化失败')
    return lib,rate


def voices():
    lib,_=init_library()
    try:
        lib.espeak_ListVoices.restype=C.POINTER(C.POINTER(Voice))
        lib.espeak_ListVoices.argtypes=[C.POINTER(Voice)]
        entries=lib.espeak_ListVoices(None)
        result=[]
        i=0
        while entries[i]:
            v=entries[i].contents
            if v.languages:
                code=v.languages[1:].decode(errors='replace')
                result.append((v.name.decode(errors='replace'),code,v.identifier.decode(errors='replace')))
            i+=1
        return result
    finally:lib.espeak_Terminate()


def synthesize(text,path,voice='en-us',speed=175):
    if not text.strip():raise ValueError('请输入要朗读的文字')
    if not 80<=speed<=450:raise ValueError('语速须在 80–450 词/分钟之间')
    lib,rate=init_library()
    callback_type=C.CFUNCTYPE(C.c_int,C.POINTER(C.c_short),C.c_int,C.c_void_p)
    try:
        if lib.espeak_SetVoiceByName(voice.encode()):raise ValueError('无法加载所选音色')
        lib.espeak_SetParameter(1,speed,0)
        data=text.encode('utf-8')+b'\0'
        with wave.open(str(path),'wb') as out:
            out.setparams((1,2,rate,0,'NONE','not compressed'))
            @callback_type
            def collect(samples,count,events):
                if samples and count>0:
                    out.writeframesraw(C.string_at(samples,count*2))
                return 0
            lib.espeak_SetSynthCallback(collect)
            lib.espeak_Synth.argtypes=[C.c_void_p,C.c_size_t,C.c_uint,C.c_int,C.c_uint,C.c_uint,C.c_void_p,C.c_void_p]
            if lib.espeak_Synth(data,len(data),0,1,0,1,None,None):raise RuntimeError('语音合成失败')
            lib.espeak_Synchronize()
    finally:lib.espeak_Terminate()


class SpeechStore:
    def __init__(self,directory=None):
        self.root=Path(directory or Path(os.environ.get('XDG_CONFIG_HOME',Path.home()/'.config'))/'manggo-replica')
        self.root.mkdir(mode=0o700,parents=True,exist_ok=True)
        self.path=self.root/'speech-services.sqlite3'
        with self.db() as db:
            first=db.execute("SELECT 1 FROM sqlite_master WHERE type='table' AND name='voices'").fetchone() is None
            db.execute('CREATE TABLE IF NOT EXISTS voices(id INTEGER PRIMARY KEY, name TEXT, voice TEXT, speed INTEGER, enabled INTEGER)')
            if first:db.execute("INSERT INTO voices(name,voice,speed,enabled) VALUES('eSpeak NG','en-us',175,1)")

    @contextmanager
    def db(self):
        with closing(sqlite3.connect(self.path)) as db:
            db.row_factory=sqlite3.Row
            with db:yield db

    def list(self):
        with self.db() as db:return [dict(r) for r in db.execute('SELECT * FROM voices ORDER BY id')]
    def save(self,ident,name,voice,speed,enabled):
        if not name.strip():raise ValueError('请填写服务名称')
        with self.db() as db:
            if ident is None:
                return db.execute('INSERT INTO voices(name,voice,speed,enabled) VALUES(?,?,?,?)',(name,voice,speed,enabled)).lastrowid
            db.execute('UPDATE voices SET name=?,voice=?,speed=?,enabled=? WHERE id=?',(name,voice,speed,enabled,ident))
            return ident
    def remove(self,ident):
        with self.db() as db:db.execute('DELETE FROM voices WHERE id=?',(ident,))




def main():
    import argparse
    parser=argparse.ArgumentParser()
    group=parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--wav',type=Path);group.add_argument('--speak',action='store_true')
    parser.add_argument('--voice',default='en-us');parser.add_argument('--rate',default=175,type=int)
    parser.add_argument('--cloud-directory',type=Path)
    args=parser.parse_args();text=sys.stdin.read()
    from speech_cloud import synthesize as cloud_synthesize,settings
    if args.wav and args.cloud_directory:
        cloud_synthesize(text,args.wav,args.cloud_directory);return
    if args.wav:synthesize(text,args.wav,args.voice,args.rate);return
    store=SpeechStore()
    if settings(store.root).get('service'):
        with tempfile.TemporaryDirectory() as tmp:
            wav=Path(tmp)/'speech.wav';cloud_synthesize(text,wav,store.root)
            subprocess.run(['pw-play',str(wav)],check=True)
        return
    service=next((s for s in store.list() if s['enabled']),None)
    if not service:raise ValueError('没有启用的语音服务')
    with tempfile.TemporaryDirectory() as tmp:
        wav=Path(tmp)/'speech.wav'
        synthesize(text,wav,service['voice'],service['speed'])
        subprocess.run(['pw-play',str(wav)],check=True)


if __name__=='__main__':
    try:main()
    except (RuntimeError,ValueError,OSError,subprocess.CalledProcessError) as exc:
        print(str(exc),file=sys.stderr);sys.exit(1)

_widget_names=('QProcess', 'Qt', 'QCheckBox', 'QComboBox', 'QDialog', 'QDialogButtonBox', 'QFormLayout', 'QHBoxLayout', 'QLabel', 'QLineEdit', 'QListWidget', 'QListWidgetItem', 'QMessageBox', 'QPlainTextEdit', 'QPushButton', 'QSpinBox', 'QVBoxLayout', 'QWidget', 'SpeechPage')
__all__=[key for key in globals() if not key.startswith('_')]+list(_widget_names)
def __getattr__(name):
    if name in _widget_names:
        import legacy_speech_service
        return getattr(legacy_speech_service, name)
    raise AttributeError(name)
