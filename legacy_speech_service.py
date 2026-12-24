"""Qt compatibility widgets. Data services stay usable without Qt."""
import speech_service as core
globals().update({k:v for k,v in vars(core).items() if not k.startswith("_")})
from PyQt6.QtCore import QProcess, Qt

from PyQt6.QtWidgets import (
    QCheckBox,QComboBox,QDialog,QDialogButtonBox,QFormLayout,QHBoxLayout,
    QLabel,QLineEdit,QListWidget,QListWidgetItem,QMessageBox,QPlainTextEdit,
    QPushButton,QSpinBox,QVBoxLayout,QWidget,
)

class SpeechPage(QWidget):
    def __init__(self,directory=None,parent=None):
        super().__init__(parent)
        self.store=SpeechStore(directory)
        self.folder=tempfile.TemporaryDirectory()
        self.preview=Path(self.folder.name)/'preview.wav'
        layout=QVBoxLayout(self)
        self.items=QListWidget();layout.addWidget(self.items)
        bar=QHBoxLayout();layout.addLayout(bar)
        for label,slot in [('添加语音服务',lambda:self.edit(True)),('编辑',lambda:self.edit(False)),('删除',self.remove)]:
            b=QPushButton(label);b.clicked.connect(slot);bar.addWidget(b)
        from speech_cloud import configure
        output=QPushButton('朗读输出');output.clicked.connect(lambda:configure(self,self.store.root));bar.addWidget(output)
        self.enabled=QCheckBox('启用')
        self.enabled.toggled.connect(self.toggle);bar.addWidget(self.enabled)
        self.text=QPlainTextEdit();self.text.setPlaceholderText('输入试听文本');layout.addWidget(self.text)
        buttons=QHBoxLayout();layout.addLayout(buttons)
        for label,slot in [('试听',self.play),('停止',self.stop)]:
            b=QPushButton(label);b.clicked.connect(slot);buttons.addWidget(b)
        self.status=QLabel();layout.addWidget(self.status)
        self.process=QProcess(self);self.process.finished.connect(self.finished)
        self.process.errorOccurred.connect(self.failed)
        self.playing=False
        self.cancelled=False
        self.items.currentRowChanged.connect(self.selected)
        self.reload()

    def reload(self,ident=None):
        self.items.clear()
        for record in self.store.list():
            item=QListWidgetItem(record['name']);item.setData(Qt.ItemDataRole.UserRole,record)
            self.items.addItem(item)
            if record['id']==ident:self.items.setCurrentItem(item)
        if self.items.currentRow()<0 and self.items.count():self.items.setCurrentRow(0)
        self.selected()
    def record(self):
        item=self.items.currentItem()
        return item.data(Qt.ItemDataRole.UserRole) if item else None
    def selected(self):
        r=self.record()
        self.enabled.blockSignals(True);self.enabled.setEnabled(bool(r))
        self.enabled.setChecked(bool(r and r['enabled']));self.enabled.blockSignals(False)
    def toggle(self,on):
        r=self.record()
        if r:self.store.save(r['id'],r['name'],r['voice'],r['speed'],on);self.reload(r['id'])
    def edit(self,new):
        r=None if new else self.record()
        if not new and not r:return
        d=QDialog(self);d.setWindowTitle('添加语音服务' if new else '编辑语音服务')
        form=QFormLayout(d)
        name=QLineEdit(r['name'] if r else 'eSpeak NG')
        form.addRow('服务名称',name)
        combo=QComboBox()
        try:
            for title,lang,identifier in voices():combo.addItem(f'{title} · {lang}',identifier)
        except RuntimeError as err:self.status.setText(str(err));return
        wanted=r['voice'] if r else 'en-us'
        idx=combo.findData(wanted)
        if idx<0:combo.addItem(wanted,wanted);idx=combo.count()-1
        combo.setCurrentIndex(idx);form.addRow('音色',combo)
        speed=QSpinBox();speed.setRange(80,450);speed.setValue(r['speed'] if r else 175);form.addRow('语速',speed)
        btn=QDialogButtonBox(QDialogButtonBox.StandardButton.Save|QDialogButtonBox.StandardButton.Cancel)
        btn.accepted.connect(d.accept);btn.rejected.connect(d.reject);form.addRow(btn)
        if d.exec():
            try:ident=self.store.save(r['id'] if r else None,name.text(),combo.currentData(),speed.value(),r['enabled'] if r else True)
            except ValueError as err:self.status.setText(str(err));return
            self.reload(ident)
    def remove(self):
        r=self.record()
        if r and QMessageBox.question(self,'删除','删除此语音服务？')==QMessageBox.StandardButton.Yes:
            self.store.remove(r['id']);self.reload()
    def play(self):
        if self.process.state()!=QProcess.ProcessState.NotRunning:return
        r=self.record()
        from speech_cloud import settings
        cloud=settings(self.store.root).get('service')
        if not cloud and (not r or not r['enabled']):self.status.setText('请选择已启用的语音服务');return
        text=self.text.toPlainText().strip()
        if not text:self.status.setText('请输入试听文本');return
        self.cancelled=False;self.playing=False;self.status.setText('正在合成')
        args=['--cloud-directory',str(self.store.root)] if cloud else ['--voice',r['voice'],'--rate',str(r['speed'])]
        self.process.start(sys.executable,[str(Path(__file__).with_name('speech_service.py')),'--wav',str(self.preview),*args])
        self.process.write(text.encode());self.process.closeWriteChannel()
    def stop(self):
        self.cancelled=True
        if self.process.state()!=QProcess.ProcessState.NotRunning:self.process.kill()
        self.status.setText('已停止')
    def failed(self,error):
        if self.cancelled:return
        if error==QProcess.ProcessError.FailedToStart:self.status.setText('无法启动语音服务或播放器')
    def finished(self,code,status):
        if self.cancelled:return
        if code:
            self.status.setText(bytes(self.process.readAllStandardError()).decode(errors='replace').strip() or '语音服务失败');return
        if self.playing:self.status.setText('播放完成');self.playing=False;return
        self.playing=True;self.status.setText('正在播放');self.process.start('pw-play',[str(self.preview)])
