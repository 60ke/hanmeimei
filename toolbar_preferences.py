"""Configurable screenshot toolbar and overflow menu, shared by the editor and preferences."""
from PyQt6.QtCore import QMimeData, QPoint, QSize, Qt
from PyQt6.QtGui import QAction, QDrag, QIcon
from PyQt6.QtWidgets import (QApplication,QGridLayout,QHBoxLayout,QLabel,QMenu,QPushButton,
                             QToolButton,QVBoxLayout,QWidget)

from profile_options import TOOLS, TOOL_NAMES as NAMES, MIME, normalize

def apply_toolbar(buttons,row,config):
    order=normalize(config)
    for name in order["toolbar"]:row.addWidget(buttons[name])
    menu=buttons["更多"].menu()
    anchor=menu.actions()[0] if menu.actions() else None
    if order["more"]:
        sep=menu.insertSeparator(anchor)
    for name in order["more"]:
        button=buttons[name]
        row.removeWidget(button);button.hide()
        action=QAction(button.icon(),name,menu);action.triggered.connect(button.click)
        if button.shortcut():
            action.setShortcut(button.shortcut())
            buttons["更多"].addAction(action)
        menu.insertAction(sep,action)
        def sync(b=button,a=action):
            a.setEnabled(b.isEnabled());a.setCheckable(b.isCheckable());a.setChecked(b.isChecked())
        sync();menu.aboutToShow.connect(sync)


class Tool(QToolButton):
    def __init__(self,name,icon,glyph,board):
        super().__init__()
        self.name=name;self.board=board;self.start=QPoint()
        self.setAccessibleName(name);self.setToolTip(name);self.setFixedSize(32,32)
        self.setAutoRaise(True);self.setIconSize(QSize(16,16))
        artwork=QIcon.fromTheme(icon)
        if artwork.isNull():self.setText(glyph)
        else:self.setIcon(artwork)
        self.clicked.connect(self.actions_menu)

    def mousePressEvent(self,event):
        self.start=event.position().toPoint()
        super().mousePressEvent(event)

    def mouseMoveEvent(self,event):
        if event.buttons() & Qt.MouseButton.LeftButton and (event.position().toPoint()-self.start).manhattanLength()>=QApplication.startDragDistance():
            drag=QDrag(self);mime=QMimeData();mime.setData(MIME,self.name.encode())
            drag.setMimeData(mime);drag.setPixmap(self.grab());drag.exec(Qt.DropAction.MoveAction)
            self.setDown(False)
        else:super().mouseMoveEvent(event)

    def actions_menu(self):
        current=self.board.location(self.name);pos=self.board.order[current].index(self.name)
        menu=QMenu(self)
        menu.setAttribute(Qt.WidgetAttribute.WA_DeleteOnClose)
        left=menu.addAction("向前移动");left.setEnabled(pos>0)
        left.triggered.connect(lambda:self.board.move(self.name,current,pos-1))
        right=menu.addAction("向后移动");right.setEnabled(pos<len(self.board.order[current])-1)
        right.triggered.connect(lambda:self.board.move(self.name,current,pos+2))
        target="more" if current=="toolbar" else "toolbar"
        move=menu.addAction("移到更多菜单" if current=="toolbar" else "移到工具栏")
        move.setEnabled(self.name!="更多");move.triggered.connect(lambda:self.board.move(self.name,target,None))
        menu.popup(self.mapToGlobal(self.rect().bottomLeft()))


class DropGrid(QWidget):
    def __init__(self,board,key):
        super().__init__();self.board=board;self.key=key;self.setAcceptDrops(True)
        self.grid=QGridLayout(self);self.grid.setSpacing(2);self.grid.setContentsMargins(4,4,4,4)
        self.grid.setAlignment(Qt.AlignmentFlag.AlignLeft|Qt.AlignmentFlag.AlignTop)
        self.setMinimumHeight(40)
    def dragEnterEvent(self,event):
        if isinstance(event.source(),Tool) and event.source().board is self.board and event.mimeData().hasFormat(MIME):
            if self.key!="more" or event.source().name!="更多":event.acceptProposedAction()
    def dropEvent(self,event):
        source=event.source()
        if not isinstance(source,Tool) or source.board is not self.board:return
        point=event.position().toPoint();target=self.childAt(point)
        index=None
        if isinstance(target,Tool):
            index=self.board.order[self.key].index(target.name)
            if point.x()>target.geometry().center().x():index+=1
        self.board.move(source.name,self.key,index);event.acceptProposedAction()


class ToolbarPreferences(QWidget):
    def __init__(self,config,save):
        super().__init__();self.order=normalize(config);self.save=save
        layout=QVBoxLayout(self);layout.setContentsMargins(0,12,0,12);layout.setSpacing(6)
        layout.addWidget(QLabel("拖动图标调整顺序，或在工具条和「更多」菜单之间移动。"))
        self.grids={};self.tools={name:Tool(name,icon,glyph,self) for name,icon,glyph in TOOLS}
        for key in ("toolbar","more"):
            if key=="more":layout.addWidget(QLabel("更多"))
            grid=DropGrid(self,key);self.grids[key]=grid;layout.addWidget(grid)
        bottom=QHBoxLayout();bottom.addStretch()
        reset=QPushButton("恢复默认");reset.clicked.connect(self.reset);bottom.addWidget(reset)
        layout.addLayout(bottom);self.render()

    def location(self,tool):
        return "toolbar" if tool in self.order["toolbar"] else "more"

    def move(self,tool,target,index):
        if tool not in NAMES or (tool=="更多" and target=="more"):return
        source=self.location(tool);old=self.order[source].index(tool)
        self.order[source].remove(tool)
        dest=self.order[target]
        if index is None:index=len(dest)
        elif source==target and old<index:index-=1
        dest.insert(index,tool);self.render();self.save(self.order)

    def reset(self):
        self.order=normalize({});self.render();self.save(self.order)

    def render(self):
        for grid in self.grids.values():
            while grid.grid.count():grid.grid.takeAt(0)
        for key,items in self.order.items():
            self.grids[key].setFixedHeight(8+34*max(1,(len(items)+15)//16))
            for idx,name in enumerate(items):
                button=self.tools[name]
                self.grids[key].grid.addWidget(button,idx//16,idx%16);button.show()
