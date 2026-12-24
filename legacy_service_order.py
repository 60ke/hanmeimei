"""Qt compatibility widgets. Data services stay usable without Qt."""
from service_order import *
from PyQt6.QtCore import Qt

from PyQt6.QtWidgets import (QAbstractItemView,QDialog,QDialogButtonBox,QHBoxLayout,QLabel,
                             QListWidget,QListWidgetItem,QPushButton,QVBoxLayout)

class OrderDialog(QDialog):
    def __init__(self,directory,purpose,current,parent=None):
        super().__init__(parent)
        self.setWindowTitle('服务顺序');self.directory=directory;self.purpose=purpose
        self.resize(420,340)
        layout=QVBoxLayout(self);layout.addWidget(QLabel('勾选启用的服务。靠前的服务优先，失败后尝试下一项。'))
        self.list=QListWidget();self.list.setDragDropMode(QAbstractItemView.DragDropMode.InternalMove);layout.addWidget(self.list)
        available={key:title for title,key in choices(directory,purpose)}
        old=records(directory,purpose)
        fallback={'translation':'local','ocr':'paddle','speech':''}[purpose]
        if not old:
            suggested=current if current in available else fallback
            old=[(suggested,True)]
        listed={key for key,_ in old}
        for ident,checked in old+[(key,False) for key in available if key not in listed]:
            if ident not in available:continue
            item=QListWidgetItem(available[ident]);item.setData(Qt.ItemDataRole.UserRole,ident)
            item.setFlags(item.flags()|Qt.ItemFlag.ItemIsUserCheckable)
            item.setCheckState(Qt.CheckState.Checked if checked else Qt.CheckState.Unchecked);self.list.addItem(item)
        self.list.setCurrentRow(0)
        row=QHBoxLayout();layout.addLayout(row)
        for title,delta in [('上移',-1),('下移',1)]:
            button=QPushButton(title);button.clicked.connect(lambda _,d=delta:self.move(d));row.addWidget(button)
        buttons=QDialogButtonBox(QDialogButtonBox.StandardButton.Save|QDialogButtonBox.StandardButton.Cancel)
        buttons.accepted.connect(self.save);buttons.rejected.connect(self.reject);layout.addWidget(buttons)

    def move(self,delta):
        index=self.list.currentRow();target=index+delta
        if index>=0 and 0<=target<self.list.count():
            item=self.list.takeItem(index);self.list.insertItem(target,item);self.list.setCurrentRow(target)

    def save(self):
        from services_ui import ServiceStore
        rows=[]
        for index in range(self.list.count()):
            item=self.list.item(index)
            rows.append((item.data(Qt.ItemDataRole.UserRole),item.checkState()==Qt.CheckState.Checked))
        save_order(self.directory,self.purpose,rows)
        self.accept()
