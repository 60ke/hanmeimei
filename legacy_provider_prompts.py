"""Qt compatibility widgets. Data services stay usable without Qt."""
from provider_prompts import *
from PyQt6.QtWidgets import (QComboBox,QWidget,QHBoxLayout,QLabel,QPlainTextEdit,
    QPushButton,QTableWidget,QVBoxLayout)

class PromptEditor(QWidget):
    def __init__(self,rows,parent=None):
        super().__init__(parent)
        layout=QVBoxLayout(self)
        layout.setContentsMargins(0,0,0,0)
        self.table=QTableWidget(0,2);self.table.setHorizontalHeaderLabels(['角色','消息内容'])
        self.table.horizontalHeader().setStretchLastSection(True);layout.addWidget(self.table)
        for row in rows:self.append(row)
        row=QHBoxLayout();layout.addLayout(row)
        for label,fn in [('添加消息',lambda:self.append({'role':'user','content':''})),('删除',self.remove),('上移',lambda:self.move(-1)),('下移',lambda:self.move(1))]:
            b=QPushButton(label);b.clicked.connect(fn);row.addWidget(b)
        self.status=QLabel('支持 {text}、{source_language}、{target_language}、{recognition_language} 等变量。');layout.addWidget(self.status)
    def append(self,row):
        i=self.table.rowCount();self.table.insertRow(i)
        role=QComboBox();role.addItems(ROLES);role.setCurrentText(row['role'])
        content=QPlainTextEdit(row['content'])
        self.table.setCellWidget(i,0,role);self.table.setCellWidget(i,1,content);self.table.setRowHeight(i,70);self.table.setCurrentCell(i,0)
    def remove(self):
        index=self.table.currentRow()
        if index>=0:self.table.removeRow(index)
    def values(self):
        return [{'role':self.table.cellWidget(i,0).currentText(),'content':self.table.cellWidget(i,1).toPlainText()} for i in range(self.table.rowCount())]
    def move(self,delta):
        src=self.table.currentRow();dest=src+delta;rows=self.values()
        if src<0 or dest<0 or dest>=len(rows):return
        rows[src],rows[dest]=rows[dest],rows[src];self.table.setRowCount(0)
        for row in rows:self.append(row)
        self.table.setCurrentCell(dest,0)
