"""Qt compatibility widgets. Data services stay usable without Qt."""
from service_options import *
from PyQt6.QtWidgets import QCheckBox,QComboBox,QDoubleSpinBox,QFormLayout,QLineEdit,QSpinBox,QPlainTextEdit,QWidget

class OptionEditor(QWidget):
    def __init__(self):
        super().__init__()
        self.form=QFormLayout(self)
        self.widgets={}
    def reset(self,kind,saved,purpose='translation'):
        while self.form.rowCount():self.form.removeRow(0)
        self.widgets={};self.kind=kind;self.inactive={}
        hidden={'translation':{'ocrPrompt','ocrMessages'},'ocr':{'systemPrompt','promptMessages'},'speech':set()}[purpose]
        for key,default in fields(kind).items():
            if key=='timeoutMs':continue
            if key in hidden:
                if key in saved:self.inactive[key]=saved[key]
                continue
            value=saved.get(key,default)
            if type(default) is list:
                from provider_prompts import PromptEditor
                w=PromptEditor(value)
            elif key=='voice':
                from voice_presets import VOICES
                w=QComboBox();w.setEditable(True);w.addItems(VOICES.get(kind,[default]));w.setCurrentText(value)
            elif key in CHOICES:
                w=QComboBox();w.addItems(CHOICES[key]);w.setCurrentText(value)
            elif type(default) is bool:
                w=QCheckBox();w.setChecked(value)
            elif type(default) in (int,float):
                w=QSpinBox() if type(default) is int else QDoubleSpinBox()
                w.setRange(*bounds(kind,key));w.setValue(value)
                if type(default) is float:w.setSingleStep(.1)
            elif key in ('systemPrompt','ocrPrompt','instructions'):
                w=QPlainTextEdit();w.setMaximumHeight(70);w.setPlainText(value)
            else:
                w=QLineEdit(value)
            self.widgets[key]=w;self.form.addRow(LABELS[key],w)
    def values(self):
        def read(w):
            from provider_prompts import PromptEditor
            if isinstance(w,PromptEditor):return w.values()
            if isinstance(w,QComboBox):return w.currentText()
            if isinstance(w,QCheckBox):return w.isChecked()
            if isinstance(w,(QDoubleSpinBox,QSpinBox)):return w.value()
            if isinstance(w,QPlainTextEdit):return w.toPlainText()
            return w.text()
        return clean(self.kind,self.inactive|{k:read(w) for k,w in self.widgets.items()})
