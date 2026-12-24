"""Qt compatibility widgets. Data services stay usable without Qt."""
from services_ui import *
from PyQt6.QtCore import QProcess, QSignalBlocker, Qt

from PyQt6.QtWidgets import (QComboBox,QDialog,QFormLayout,QHBoxLayout,QLabel,QLineEdit,
    QMessageBox,QPushButton,QVBoxLayout)

class ServicesDialog(QDialog):
    def __init__(self,store,refresh,parent=None,*,purpose="translation"):
        super().__init__(parent)
        self.store,self.refresh=store,refresh
        self.purpose=purpose
        self.purpose_title={'translation':'翻译','ocr':'识别','speech':'语音'}[purpose]
        self.setWindowTitle('添加'+self.purpose_title+'服务')
        from service_editor import build
        build(self,PROVIDERS)
        self.worker=QProcess(self)
        self.worker.finished.connect(self.checked)
        self.selector.currentIndexChanged.connect(self.select)
        self.kind.currentIndexChanged.connect(self.on_kind)
        self.reload()

    def back(self):
        from service_picker import choose
        if self.purpose=='translation':
            from service_picker import choose_translation
            key=choose_translation(self,PROVIDERS)
        else:
            key=choose(self,'选择服务',[(self.kind.itemText(i),self.kind.itemData(i)) for i in range(self.kind.count())])
        if key:
            self.selector.setCurrentIndex(0)
            self.kind.setCurrentIndex(self.kind.findData(key))

    def supports(self,kind):
        if self.purpose=="speech":return kind in vendor_speech.TTS
        return kind in IMAGE_SERVICES if self.purpose=="ocr" else kind not in vendor.OCR and kind not in vendor_speech.TTS

    def model_field(self,kind):
        self.endpoint_stack.setCurrentWidget(self.deepl_endpoint if kind=='deepl' else self.endpoint)
        self.second_secret.setVisible(kind in ("iflytek-tts","aihubmix"))
        self.second_secret_label.setVisible(kind in ("iflytek-tts","aihubmix"))
        self.second_secret_label.setText('余额查询密钥' if kind=='aihubmix' else 'API Secret')
        self.balance_button.setVisible(kind in ('aihubmix','deepseek','kimi','deepl'))
        labels={**vendor.ACCOUNT_LABELS,**vendor_speech.ACCOUNT_LABELS}
        self.model_label.setText(labels.get(kind,"模型名称"))
        self.vendor_heading.setText(PROVIDERS[kind][0])
        model_visible=kind in MODEL_SERVICES or kind in labels or kind in vendor_speech.TTS
        self.model.setVisible(model_visible);self.model_label.setVisible(model_visible)
        token_visible=kind!='lingva'
        self.token.setVisible(token_visible);self.token_label.setVisible(token_visible)
        self.delete_button.setVisible(bool(self.selector.currentData()))
        self.heading.setText(('编辑' if self.selector.currentData() else '添加')+self.purpose_title+'服务')

    def reload(self,ident=None):
        with QSignalBlocker(self.selector):
            self.selector.clear();self.selector.addItem('新建服务','')
            for s in self.store.list():
                if self.supports(s['kind']): self.selector.addItem(s['name'],s['id'])
            self.selector.setCurrentIndex(max(0,self.selector.findData(ident)))
            self.selector.setVisible(self.selector.count()>1)
            self.selector_label.setVisible(self.selector.count()>1)
        self.select()

    def select(self):
        ident=self.selector.currentData()
        with QSignalBlocker(self.kind):
            if ident:
                s=self.store.load(ident)
                self.kind.setCurrentIndex(self.kind.findData(s['kind']))
                self.reset_options(s['kind'],s.get('options',{}))
                for key in ('name','endpoint','model','token'):getattr(self,key).setText(s[key])
                if s['kind']=='iflytek-tts':
                    api_key,secret=json.loads(s['token']) if s['token'] else ('','')
                    self.token.setText(api_key);self.second_secret.setText(secret)
                elif s['kind']=='aihubmix':self.second_secret.setText(s.get('balance_token',''))
            else:
                self.kind.setCurrentIndex(self.kind.findData("openai-tts" if self.purpose=="speech" else "openai"))
                self.on_kind()
        self.model_field(self.kind.currentData())

    def reset_options(self,kind,saved):
        self.options.reset(kind,saved,self.purpose)
        self.timeout.setValue(saved.get('timeoutMs',30000))
        if 'showBalance' in self.options.widgets:
            self.options.widgets['showBalance'].toggled.connect(self.balance_button.setEnabled)
            self.balance_button.setEnabled(self.options.widgets['showBalance'].isChecked())
        self.advanced.setVisible(bool(self.options.widgets))
        if not self.options.widgets:self.advanced.setChecked(False)

    def on_kind(self):
        kind=self.kind.currentData()
        self.reset_options(kind,{})
        self.name.setText(PROVIDERS[kind][0])
        self.endpoint.setText(PROVIDERS[kind][1])
        self.token.clear();self.second_secret.clear()
        self.model.setText(vendor_speech.TTS[kind][2] if kind in vendor_speech.TTS and kind not in vendor_speech.ACCOUNT_LABELS else vendor.DEFAULT_MODELS.get(kind,{}).get(self.purpose,'glm-ocr' if kind=='glm-ocr' else ''))
        self.model_field(kind)

    def draft(self):
        record=dict(id=self.selector.currentData() or str(uuid.uuid4()),kind=self.kind.currentData(),
            **{key:getattr(self,key).text().strip() for key in ('name','endpoint','model','token')})

        record['purpose']=self.purpose
        record['options']=self.options.values()
        if self.timeout.value()!=30000:record['options']['timeoutMs']=self.timeout.value()
        if record['kind']=='iflytek-tts':
            if not (record['token'] and self.second_secret.text().strip()):raise ValueError('请填写 API Key 与 API Secret')
            record['token']=json.dumps([record['token'],self.second_secret.text().strip()])
        if record['kind']=='aihubmix':record['balance_token']=self.second_secret.text().strip()
        return record

    def balance_check(self):
        if self.worker.state()!=QProcess.ProcessState.NotRunning:return
        try:config=self.draft()
        except ValueError as error:self.status.setText(str(error));return
        self.status.setText('正在查询余额…')
        self.worker.start(sys.executable,[str(Path(__file__).with_name('services_ui.py')),'--balance'])
        self.worker.write(json.dumps(config).encode());self.worker.closeWriteChannel()

    def save(self):
        try:s=self.draft();self.store.put(s)
        except ValueError as e:self.status.setText(str(e));return
        self.refresh();self.reload(s['id']);self.status.setText('已保存')

    def remove(self):
        ident=self.selector.currentData()
        if ident and QMessageBox.question(self,'删除服务','删除此服务及密钥？')==QMessageBox.StandardButton.Yes:
            self.store.delete(ident);self.refresh();self.reload()

    def check(self):
        if self.worker.state()!=QProcess.ProcessState.NotRunning:return
        try: config=self.draft()
        except ValueError as error:self.status.setText(str(error));return
        self.status.setText('连接中…')
        self.worker.start(sys.executable,[str(Path(__file__).with_name('services_ui.py')),'--check'])
        self.worker.write(json.dumps({'config':config,'purpose':self.purpose}).encode());self.worker.closeWriteChannel()

    def checked(self,code,status):
        result=self.worker.readAllStandardError() if code else self.worker.readAllStandardOutput()
        self.status.setText(bytes(result).decode(errors='replace').strip())

def attach_services(settings):
    store=ServiceStore(settings.directory)
    combo=settings.engine
    def refresh():
        current=settings.preferences().get('engine','local')
        with QSignalBlocker(combo):
            for i in reversed(range(combo.count())):
                if str(combo.itemData(i)).startswith('service:'):combo.removeItem(i)
            for s in store.list():
                if s['kind'] not in vendor.OCR and s['kind'] not in vendor_speech.TTS:combo.addItem(s['name'],'service:'+s['id'])
            if isinstance(current,str) and current.startswith('service:') and combo.findData(current)<0:
                combo.addItem('已删除的翻译服务',current)
            index=combo.findData(current)
            if index>=0:combo.setCurrentIndex(index)
        if hasattr(settings,"translation_panel"):settings.translation_panel.render()
    if combo.findData('ordered')<0:combo.addItem('按启用顺序调用','ordered')
    btn=QPushButton('添加翻译服务')
    servicepage=settings.stack.widget(settings.pages[('服务设置','翻译')].data(0,Qt.ItemDataRole.UserRole))
    layout=servicepage.content_layout;layout.insertWidget(layout.count()-1,btn)
    def open_dialog(ident=None):
        key=None
        if not isinstance(ident,str):
            from service_picker import choose_translation
            key=choose_translation(settings,PROVIDERS)
            if not key:return
        settings.services_dialog=ServicesDialog(store,refresh,settings)
        if key:
            settings.services_dialog.kind.setCurrentIndex(settings.services_dialog.kind.findData(key))
        else:
            settings.services_dialog.reload(ident)
        settings.services_dialog.show()
    order=QPushButton('服务顺序');layout.insertWidget(layout.count()-1,order)
    btn.clicked.connect(open_dialog);refresh()
    from service_panel import attach
    settings.translation_panel=attach(settings,layout,"translation",combo,open_dialog,refresh,btn,order)
