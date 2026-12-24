"""Ordering, explicit enablement and failure handling for service chains."""
import subprocess
ORDERED='ordered'
PURPOSES={'translation','ocr','speech'}

def choices(directory,purpose):
    from services_ui import ServiceStore,IMAGE_SERVICES
    import vendor_services,vendor_speech
    from plugin_choice import plugin_services
    base={'translation':[('本地中英模型','local'),('MyMemory（在线）','online'),('英文词典 ECDICT','ecdict')],
          'ocr':[('PaddleOCR','paddle'),('Tesseract','tesseract')],'speech':[('系统 TTS','')]}
    out=list(base[purpose])
    for row in ServiceStore(directory).list():
        k=row['kind']
        eligible={'translation':k not in vendor_services.OCR and k not in vendor_speech.TTS,
                  'ocr':k in IMAGE_SERVICES,'speech':k in vendor_speech.TTS or k=='openai'}[purpose]
        if eligible:out.append((row['name'],('' if purpose=='speech' else 'service:')+row['id']))
    return out+plugin_services(purpose)

def records(directory,purpose):
    from services_ui import ServiceStore
    with ServiceStore(directory).db() as db:
        return [(row[0],bool(row[1])) for row in db.execute('SELECT service,enabled FROM provider_order WHERE purpose=? ORDER BY ordinal',(purpose,))]

def save_order(directory,purpose,rows):
    from services_ui import ServiceStore
    with ServiceStore(directory).db() as db:
        db.execute("DELETE FROM provider_order WHERE purpose=?",(purpose,))
        db.executemany("INSERT INTO provider_order VALUES(?,?,?,?)",[(purpose,key,idx,int(checked)) for idx,(key,checked) in enumerate(rows)])

def enabled(directory,purpose):
    return [ident for ident,checked in records(directory,purpose) if checked]

def run(directory,purpose,call):
    rows=enabled(directory,purpose)
    if not rows:raise ValueError('请先在服务顺序中启用至少一个服务')
    failures=[]
    for ident in rows:
        try:
            value=call(ident)
            if isinstance(value,str) and not value.strip():raise ValueError('服务未返回结果')
            return value
        except (OSError,ValueError,RuntimeError,subprocess.SubprocessError,KeyError) as error:
            failures.append(str(error))
    raise ValueError('已启用的服务均未成功：'+'；'.join(failures))

def __getattr__(name):
    if name in ('OrderDialog',):
        import legacy_service_order
        return getattr(legacy_service_order, name)
    raise AttributeError(name)
