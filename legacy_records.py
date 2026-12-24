"""Qt compatibility widgets. Data services stay usable without Qt."""
from records import *
from PyQt6.QtCore import Qt

from PyQt6.QtWidgets import (
    QAbstractItemView, QCheckBox, QComboBox, QDialog, QDialogButtonBox,
    QHBoxLayout, QHeaderView, QLabel, QSpinBox, QLineEdit, QMessageBox, QPushButton,
    QTableWidget, QTableWidgetItem, QVBoxLayout, QWidget,
)

class RecordsPage(QWidget):
    def __init__(self, store, vocabulary=False, parent=None):
        super().__init__(parent)
        self.store, self.vocabulary = store, vocabulary
        layout = QVBoxLayout(self)
        if not vocabulary:layout.setContentsMargins(24,18,24,16)
        bar = QHBoxLayout()
        self.kind = QComboBox()
        self.kind.setProperty('manggoTranslateOptions',True)
        self.kind.setAccessibleName('全部记录')
        self.kind.addItem('全部记录', '')
        for key, name in KINDS.items():
            self.kind.addItem(name, key)
        if not vocabulary:
            bar.addWidget(self.kind)
        self.query = QLineEdit()
        self.query.setPlaceholderText('搜索原文或译文' if vocabulary else '搜索历史记录')
        bar.addWidget(self.query)
        def action(title, callback, target=bar):
            button = QPushButton(title)
            button.clicked.connect(callback)
            target.addWidget(button)
            return button
        if not vocabulary:
            action('记录设置', self.settings)
            self.clear_button=action('清空历史记录', self.clear)
            self.clear_button.setStyleSheet('QPushButton {color:#c34042;} QPushButton:disabled {color:#cc9696;}')
        else:
            action('在线同步',self.online_sync)
            action('删除所选', self.delete)
        layout.addLayout(bar)
        from history_cards import HistoryCards
        self.table = QTableWidget(0,4) if vocabulary else HistoryCards(self)
        self.table.setHorizontalHeaderLabels(['类型','原文','结果','时间'])
        self.table.setSelectionBehavior(QAbstractItemView.SelectionBehavior.SelectRows)
        self.table.setSelectionMode(QAbstractItemView.SelectionMode.SingleSelection)
        self.table.setEditTriggers(QAbstractItemView.EditTrigger.NoEditTriggers)
        if vocabulary:self.table.horizontalHeader().setSectionResizeMode(2,QHeaderView.ResizeMode.Stretch)
        layout.addWidget(self.table)
        if not vocabulary:
            self.table.setAlternatingRowColors(False)
            self.table.verticalHeader().setVisible(False)
            from history_controls import empty_state
            self.empty,self.empty_title,self.empty_detail=empty_state();layout.addWidget(self.empty,1)
            self.record_actions=QWidget();actions=QHBoxLayout(self.record_actions);actions.setContentsMargins(0,0,0,0);actions.addStretch()
            action('加入生词本',self.save_word,actions);action('删除所选',self.delete,actions);layout.addWidget(self.record_actions)
            self.preview=QLabel();self.preview.setAlignment(Qt.AlignmentFlag.AlignCenter)
            self.preview.hide();layout.addWidget(self.preview)
            self.table.itemSelectionChanged.connect(self.preview_selected)
        if vocabulary:
            from wordbook import attach
            attach(self,layout)
        self.query.textChanged.connect(self.refresh)
        self.kind.currentIndexChanged.connect(self.refresh)
        self.refresh()

    def preview_selected(self):
        from PyQt6.QtGui import QPixmap
        row=self.table.currentRow()
        data=None
        if row>=0 and self.table.item(row,0):
            data=self.store.image(self.table.item(row,0).data(Qt.ItemDataRole.UserRole))
        if data:
            pixmap=QPixmap();pixmap.loadFromData(data,'PNG')
            self.preview.setPixmap(pixmap.scaled(600,160,Qt.AspectRatioMode.KeepAspectRatio,Qt.TransformationMode.SmoothTransformation))
        self.preview.setVisible(bool(data))
        self.record_actions.setVisible(row>=0)

    def showEvent(self, event):
        self.refresh()
        if self.vocabulary:self.refresh_plugins()
        super().showEvent(event)

    def online_sync(self):
        from vocabulary_sync_ui import SyncDialog
        SyncDialog(self).exec()
        self.refresh()

    def refresh(self):
        rows = self.store.rows(self.vocabulary,self.kind.currentData(),self.query.text())
        self.table.setRowCount(len(rows))
        if not self.vocabulary:
            from languages import REFERENCE_TAGS
            from language_options import NAMES
            aliases={tag:code for code,tag in REFERENCE_TAGS.items()}
            def language(tag):
                code=aliases.get(tag,tag);return self.table.caption(NAMES.get(code,tag))
            with self.store.connection() as db:
                self.table.pairs={ident:language(source)+" → "+language(target) for ident,source,target in
                    db.execute("SELECT entry_id,source_language,target_language FROM original_history_meta WHERE source_language<>'' AND target_language<>''")}
            filtered=bool(self.kind.currentData() or self.query.text())
            self.empty.setVisible(not rows);self.table.setVisible(bool(rows))
            from ui_locale import render
            from PyQt6.QtWidgets import QApplication
            language=getattr(getattr(QApplication.instance(),"manggo_chrome",None),"language","zh")
            text="没有匹配的历史记录。" if filtered else "暂无历史记录。"
            self.empty_title.setText(render(text,language));self.empty_detail.setVisible(not filtered)
            if rows:self.clear_button.setEnabled(True)
            elif filtered:
                with self.store.connection() as db:
                    self.clear_button.setEnabled(bool(db.execute("SELECT EXISTS(SELECT 1 FROM entries WHERE vocabulary=0)").fetchone()[0]))
            else:self.clear_button.setEnabled(False)
            self.record_actions.setVisible(bool(rows) and self.table.currentRow()>=0)
        for i,(rid,kind,src,dst,time) in enumerate(rows):
            for j,value in enumerate([KINDS[kind],src,dst,time]):
                item = QTableWidgetItem(value)
                item.setData(Qt.ItemDataRole.UserRole,rid)
                self.table.setItem(i,j,item)
            if not self.vocabulary and (rid in self.table.expanded or self.table.rowHeight(i)!=125):self.table.measure(i)

    def open_record(self,row):
        from PyQt6.QtWidgets import QPlainTextEdit
        owner=self.parentWidget()
        while owner and not all(hasattr(owner,attr) for attr in ("present","source","result","disclosure")):owner=owner.parentWidget()
        rid=self.table.item(row,0).data(Qt.ItemDataRole.UserRole)
        source=self.table.item(row,1).text();result=self.table.item(row,2).text()
        kind=next((key for key,name in KINDS.items() if name==self.table.item(row,0).text()),"input-translation")
        from PyQt6.QtCore import QProcess
        if owner and owner.worker.state()==QProcess.ProcessState.NotRunning and kind in ("input-translation","selection-translation","screenshot-translation","image-translation"):
            if getattr(owner,"additional_results",None):owner.additional_results.reset()
            owner.present(kind);owner.source.setPlainText(source);owner.result.setPlainText(result);owner.disclosure.setChecked(True)
            return
        dialog=QDialog(self);dialog.setWindowTitle(self.table.caption(KINDS[kind]));dialog.resize(570,390);layout=QVBoxLayout(dialog)
        image=self.store.image(rid)
        if image:
            from PyQt6.QtGui import QPixmap
            pm=QPixmap();pm.loadFromData(image);pic=QLabel();pic.setPixmap(pm.scaled(540,250,Qt.AspectRatioMode.KeepAspectRatio,Qt.TransformationMode.SmoothTransformation));layout.addWidget(pic)
        if source or result:
            body=QPlainTextEdit("\n\n".join(x for x in (source,result) if x));body.setReadOnly(True);layout.addWidget(body)
        buttons=QDialogButtonBox(QDialogButtonBox.StandardButton.Close);buttons.rejected.connect(dialog.reject);layout.addWidget(buttons)
        from ui_locale import localize_dialog
        localize_dialog(dialog);dialog.exec()

    def clear(self):
        if QMessageBox.question(self,'清空历史记录','确定清空全部历史记录？') == QMessageBox.StandardButton.Yes:
            self.store.remove(False)
            self.refresh()

    def delete(self):
        row=self.table.currentRow()
        if row>=0:
            self.store.remove(self.vocabulary,self.table.item(row,0).data(Qt.ItemDataRole.UserRole))
            self.refresh()

    def save_word(self):
        row=self.table.currentRow()
        if row>=0:
            self.store.add(self.table.item(row,1).text(),self.table.item(row,2).text(),vocabulary=True)

    def settings(self):
        from history_controls import settings_dialog
        settings_dialog(self,KINDS)

class RecordsDialog(QDialog):
    def __init__(self, store, vocabulary=False, parent=None):
        super().__init__(parent)
        self.setWindowTitle('生词本' if vocabulary else '历史记录')
        self.resize(800,450)
        QVBoxLayout(self).addWidget(RecordsPage(store,vocabulary,self))
