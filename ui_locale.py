"""Localize UI chrome while keeping model keys, source text and user data intact."""
import os
from PyQt6.QtCore import Qt
from PyQt6.QtWidgets import QAbstractButton,QComboBox,QLabel,QLineEdit,QPlainTextEdit,QTreeWidget,QMenu,QWidget

from desktop_locale import *

def localize_dialog(dialog):
    from PyQt6.QtWidgets import QApplication,QDialogButtonBox
    from PyQt6.QtCore import QLibraryInfo,QTranslator
    app=QApplication.instance()
    chrome=getattr(app,"manggo_chrome",None)
    if chrome is None:return
    for widget in [dialog,*dialog.findChildren(QWidget)]:chrome.apply(widget)
    catalog=QTranslator()
    tag={"zh":"zh_CN","zh-TW":"zh_TW","pt-BR":"pt_BR","pt-PT":"pt"}.get(chrome.language,chrome.language)
    directory=QLibraryInfo.path(QLibraryInfo.LibraryPath.TranslationsPath)
    if not catalog.load("qtbase_"+tag,directory):return
    for group in dialog.findChildren(QDialogButtonBox):
        for member in ("Ok","Save","Cancel","Close","Yes","No","Apply","Reset"):
            button=group.button(getattr(QDialogButtonBox.StandardButton,member))
            if button:
                caption=catalog.translate("QPlatformTheme","OK" if member=="Ok" else member)
                if caption:button.setText(caption)

class Chrome:
    def __init__(self):
        self.language="zh"
    def render(self,value):
        return render(value,self.language)
    def text(self,obj,key,current,store):
        prop="_manggoSource"+key
        source=obj.property(prop)
        if source is None and current not in EN:return
        if source is None or current not in KNOWN.get(source,{source}):
            source=current
            obj.setProperty(prop,source)
        translated=self.render(source)
        if translated!=current:store(translated)
    def apply(self,widget):
        if widget.property("manggoUserText"):return
        if isinstance(widget,(QLabel,QAbstractButton)):
            self.text(widget,"Caption",widget.text(),widget.setText)
        if isinstance(widget,(QLineEdit,QPlainTextEdit)):
            self.text(widget,"Hint",widget.placeholderText(),widget.setPlaceholderText)
        if not isinstance(widget,QWidget):return
        if widget.isWindow():
            self.text(widget,"Window",widget.windowTitle(),widget.setWindowTitle)
        if widget.toolTip():self.text(widget,"Tooltip",widget.toolTip(),widget.setToolTip)
        if isinstance(widget,QMenu):
            for action in widget.actions():self.text(action,"Caption",action.text(),action.setText)
        if isinstance(widget,QComboBox) and widget.property("manggoTranslateOptions"):
            role=Qt.ItemDataRole.UserRole.value+64
            for i in range(widget.count()):
                value=widget.itemText(i);source=widget.itemData(i,role)
                if source is None and value in EN:
                    source=value;widget.setItemData(i,value,role)
                if source and value in KNOWN.get(source,{source}) and self.render(source)!=value:
                    widget.setItemText(i,self.render(source))
        if isinstance(widget,QTreeWidget) and widget.objectName()=="settingsNav":
            def visit(item):
                role=Qt.ItemDataRole.UserRole.value+64;value=item.text(0)
                source=item.data(0,role) or value
                if source in EN:
                    item.setData(0,role,source);item.setText(0,self.render(source))
                for i in range(item.childCount()):visit(item.child(i))
            visit(widget.invisibleRootItem())

def install_language(app,cfg):
    chrome=getattr(app,"manggo_chrome",None)
    if chrome is None:
        chrome=Chrome();app.manggo_chrome=chrome
    chrome.language=current_language(cfg)
    for widget in app.allWidgets():chrome.apply(widget)
