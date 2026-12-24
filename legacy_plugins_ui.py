"""Qt compatibility widgets. Data services stay usable without Qt."""
import plugins_ui as core
globals().update({k:v for k,v in vars(core).items() if not k.startswith("_")})
from PyQt6.QtCore import QProcess, Qt, QUrl

from PyQt6.QtGui import QDesktopServices

from PyQt6.QtWidgets import (
    QComboBox, QDialog, QFileDialog, QHBoxLayout, QLabel, QMessageBox, QPlainTextEdit, QPushButton, QTreeWidget,
    QTreeWidgetItem, QVBoxLayout, QWidget, QStyle,
)

class PluginsPage(QWidget):
    def __init__(self,catalog=None,parent=None):
        super().__init__(parent)
        self.catalog=catalog or PluginCatalog()
        layout=QVBoxLayout(self)
        bar=QHBoxLayout()
        for name,slot in [('安装插件',self.choose),('重新加载',self.reload),('下载插件',lambda:QDesktopServices.openUrl(QUrl(CATALOG))),
                          ('插件开发指南',lambda:QDesktopServices.openUrl(QUrl.fromLocalFile(str(GUIDE))))]:
            btn=QPushButton(name);btn.clicked.connect(slot);bar.addWidget(btn)
        layout.addLayout(bar)
        layout.addWidget(QLabel('已安装插件'))
        self.empty=QWidget()
        empty_layout=QVBoxLayout(self.empty)
        empty_layout.addStretch()
        icon=QLabel()
        icon.setPixmap(self.style().standardIcon(QStyle.StandardPixmap.SP_DriveCDIcon).pixmap(24,24))
        title=QLabel('未安装插件')
        title.setStyleSheet('font-weight:600')
        for item in (icon,title,QLabel('安装插件以添加更多翻译和识别服务。')):
            item.setAlignment(Qt.AlignmentFlag.AlignCenter)
            empty_layout.addWidget(item)
        empty_layout.addStretch()
        layout.addWidget(self.empty,1)
        self.tree=QTreeWidget()
        self.tree.setHeaderLabels(['插件 / 服务','版本 / 类型'])
        layout.addWidget(self.tree)
        self.actions=QWidget()
        controls=QHBoxLayout(self.actions)
        controls.setContentsMargins(0,0,0,0)
        controls.addStretch()
        layout.addWidget(self.actions)
        for label,slot in [('配置服务',self.configure),('测试翻译服务',self.try_translation),
                           ('检查更新',self.check_update),('诊断',self.diagnostics),('卸载',self.remove)]:
            button=QPushButton(label);button.clicked.connect(slot);controls.addWidget(button)
        self.updater=QProcess(self);self.updater.finished.connect(self.update_finished)
        self.auto_checks={}
        self.auto_versions={}
        self.auto_seen=set()
        self.status=QLabel()
        layout.addWidget(self.status)
        self.reload()

    def showEvent(self,event):
        super().showEvent(event)
        self.check_visible_updates()

    def check_visible_updates(self):
        import sys
        for m in self.catalog.list():
            if m.get('_packageDialect')!='bob' or not m.get('updateUrl'):continue
            ident=m['id']
            key=ident,m['version']
            if key in self.auto_seen:continue
            self.auto_seen.add(key)
            proc=QProcess(self)
            self.auto_checks[key]=proc
            def finished(code,status,proc=proc,key=key):
                try:
                    if code:return
                    data=json.loads(bytes(proc.readAllStandardOutput()))
                    if not data.get('update'):return
                    self.auto_versions[key]=data['update']['version']
                    self.show_update_badge(key)
                finally:
                    self.auto_checks.pop(key,None);proc.deleteLater()
            proc.finished.connect(finished)
            proc.start(sys.executable,[str(Path(__file__).with_name('plugin_updates.py'))])
            proc.write(json.dumps({'directory':str(self.catalog.root),'id':ident}).encode());proc.closeWriteChannel()

    def show_update_badge(self,key):
        if key not in self.auto_versions:return
        for idx in range(self.tree.topLevelItemCount()):
            row=self.tree.topLevelItem(idx)
            if row.data(0,Qt.ItemDataRole.UserRole)==key[0] and row.text(1)==key[1]:
                button=QPushButton('可更新 · '+self.auto_versions[key])
                button.setStyleSheet('color: #188351')
                def confirm(checked=False):
                    for i in range(self.tree.topLevelItemCount()):
                        current=self.tree.topLevelItem(i)
                        if current.data(0,Qt.ItemDataRole.UserRole)==key[0]:
                            self.tree.setCurrentItem(current);self.check_update();return
                button.clicked.connect(confirm)
                self.tree.setItemWidget(row,1,button)
                return

    def selected_id(self):
        current=self.tree.currentItem()
        if current is not None:return (current.parent() or current).data(0,Qt.ItemDataRole.UserRole)

    def diagnostics(self):
        ident=self.selected_id()
        if not ident:self.status.setText('请先选择插件');return
        from plugin_diagnostics import history
        dialog=QDialog(self);dialog.setWindowTitle('插件诊断')
        layout=QVBoxLayout(dialog);view=QPlainTextEdit();view.setReadOnly(True);layout.addWidget(view)
        view.setPlainText('\n'.join(history(self.catalog.root,ident)) or '尚无诊断记录')
        dialog.resize(640,380);dialog.exec()

    def update_start(self,request):
        import sys
        self.update_request=request
        self.updater.start(sys.executable,[str(Path(__file__).with_name('plugin_updates.py'))])
        self.updater.write(json.dumps(dict(directory=str(self.catalog.root),**request)).encode())
        self.updater.closeWriteChannel()

    def check_update(self):
        if self.updater.state()!=QProcess.ProcessState.NotRunning:return
        ident=self.selected_id()
        if not ident:self.status.setText('请先选择插件');return
        if not self.catalog.metadata(ident).get('updateUrl'):
            self.status.setText('此插件未提供更新地址');return
        self.status.setText('正在检查更新…')
        self.update_start({'id':ident})

    def update_finished(self,code,status):
        if code:self.status.setText(bytes(self.updater.readAllStandardError()).decode(errors='replace').strip());return
        if 'update' in self.update_request:self.reload();self.status.setText('已更新');return
        reply=json.loads(bytes(self.updater.readAllStandardOutput()))
        update=reply['update']
        if not update:self.status.setText('已是最新可用版本');return
        if QMessageBox.question(self,'更新插件','安装版本 '+update['version']+'？\n'+str(update.get('notes',''))) == QMessageBox.StandardButton.Yes:
            self.status.setText('正在下载并校验…')
            self.update_start({'id':self.update_request['id'],'digest':reply['current'],'update':update})

    def choose(self):
        path,_=QFileDialog.getOpenFileName(self,'安装插件','','翻译插件 (*.mplugin *.bobplugin *.potext)')
        if not path:return
        try:
            try:
                m=self.catalog.install(path)
            except FileExistsError:
                if QMessageBox.question(self,'替换插件','已安装相同 ID 的插件，替换现有版本？')!=QMessageBox.StandardButton.Yes:return
                m=self.catalog.install(path,True)
            self.reload()
            self.status.setText('已导入插件包：'+m['name'])
        except (OSError,ValueError,TypeError,RuntimeError,zipfile.BadZipFile,sqlite3.Error) as error:
            QMessageBox.warning(self,'安装失败',str(error))

    def reload(self):
        self.tree.clear()
        for m in self.catalog.list():
            row=QTreeWidgetItem(self.tree,[m['name'],m['version']])
            row.setData(0,Qt.ItemDataRole.UserRole,m['id'])
            for s in m['services']:
                child=QTreeWidgetItem(row,[s.get('displayName',s['id']),KINDS[s['kind']]])
                child.setData(0,Qt.ItemDataRole.UserRole,(s['id'],s['kind']))
            row.setExpanded(True)
            self.show_update_badge((m['id'],m['version']))
        populated=self.tree.topLevelItemCount()>0
        self.empty.setVisible(not populated)
        self.tree.setVisible(populated)
        self.actions.setVisible(populated)
        if self.isVisible():self.check_visible_updates()

    def configure(self):
        row=self.tree.currentItem()
        if row is None or row.parent() is None:
            self.status.setText('请选择插件中的服务')
            return
        from plugin_config import ConfigDialog
        plugin=row.parent().data(0,Qt.ItemDataRole.UserRole)
        manifest=next(m for m in self.catalog.list() if m['id']==plugin)
        service_id,kind=row.data(0,Qt.ItemDataRole.UserRole)
        service=next(s for s in manifest['services'] if s['id']==service_id)
        self.config_dialog=ConfigDialog(self.catalog,manifest,service,self)
        self.config_dialog.show()

    def try_translation(self):
        row=self.tree.currentItem()
        if row is None or row.parent() is None:
            self.status.setText('请选择插件下的翻译服务')
            return
        service,kind=row.data(0,Qt.ItemDataRole.UserRole)
        if kind!='translation':
            self.status.setText('请选择翻译类型的服务')
            return
        self.translation_window=PluginTranslationDialog(self.catalog,row.parent().data(0,Qt.ItemDataRole.UserRole),service,self)
        self.translation_window.show()

    def remove(self):
        row=self.tree.currentItem()
        if row is None:return
        root=row.parent() or row
        if QMessageBox.question(self,'卸载插件','卸载 '+root.text(0)+'？')==QMessageBox.StandardButton.Yes:
            self.catalog.remove(root.data(0,Qt.ItemDataRole.UserRole))
            self.reload()
            self.status.setText('已卸载')

class PluginTranslationDialog(QDialog):
    def __init__(self,catalog,plugin,service,parent=None):
        super().__init__(parent)
        self.setWindowTitle('测试翻译服务')
        layout=QVBoxLayout(self)
        self.source=QPlainTextEdit()
        self.source.setPlaceholderText('原文')
        layout.addWidget(self.source)
        self.direction=QComboBox()
        self.direction.addItems(['英文 → 中文','中文 → 英文'])
        layout.addWidget(self.direction)
        self.submit=QPushButton('翻译')
        layout.addWidget(self.submit)
        self.result=QPlainTextEdit()
        self.result.setReadOnly(True)
        layout.addWidget(self.result)
        self.proc=QProcess(self)
        def start():
            if not self.source.toPlainText().strip():return
            import sys
            self.submit.setEnabled(False)
            self.result.setPlainText('翻译中…')
            lang=('en','zh-CN') if self.direction.currentIndex()==0 else ('zh-CN','en')
            self.proc.start(sys.executable,[str(Path(__file__).with_name('plugin_runtime.py'))])
            self.proc.write(json.dumps(dict(directory=str(catalog.root),plugin=plugin,service=service,
                progress=True,text=self.source.toPlainText(),source=lang[0],target=lang[1])).encode())
            self.proc.closeWriteChannel()
        self.partial=''
        self.errors=[]
        def stderr():
            while self.proc.canReadLine():
                line=bytes(self.proc.readLine()).decode(errors='replace').rstrip()
                if line.startswith('MANGGO_PROGRESS '):
                    update=json.loads(line.removeprefix('MANGGO_PROGRESS '))
                    self.partial=(self.partial+update['delta']) if 'delta' in update else update.get('snapshot',{}).get('text','')
                    self.result.setPlainText(self.partial)
                else:self.errors.append(line)
        self.proc.setReadChannel(QProcess.ProcessChannel.StandardError)
        self.proc.readyReadStandardError.connect(stderr)
        def finish(code,status):
            stderr()

            data=self.proc.readAllStandardError() if code else self.proc.readAllStandardOutput()
            self.result.setPlainText(('\n'.join(self.errors) if code else '') or bytes(data).decode(errors='replace').strip())
            self.partial='';self.errors.clear()
            self.submit.setEnabled(True)
        self.submit.clicked.connect(start)
        self.proc.finished.connect(finish)
