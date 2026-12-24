"""A term may be scoped to a language direction. Two-column files apply to all directions."""
import csv
from pathlib import Path
from languages import CODES
from languages import LANGUAGES

HEADER=['原词','译词','源语言','目标语言','启用']

def read_rows(rows):
    entries={}
    for number,row in enumerate(rows,1):
        if number==1 and row in (HEADER,HEADER[:2]):continue
        if len(row)==2:row=[*row,'*','*','1']
        if len(row)!=5:raise ValueError(f'第 {number} 行字段数量有误')
        word,value,src,dst,flag=row
        if not word.strip() or not value.strip() or any(ch in word+value for ch in '\t\n\r'):
            raise ValueError(f'第 {number} 行术语无效')
        if src not in CODES|{'*'} or dst not in CODES|{'*'} or flag not in ('0','1'):
            raise ValueError(f'第 {number} 行语言或启用状态无效')
        entries[(word,src,dst)]=(value,flag=='1')
    return entries

def serialize(entries):
    for (word,src,dst),(value,on) in entries.items():
        yield [word,value,src,dst,str(int(on))]

def load(folder):
    path=Path(folder)/'glossary.tsv'
    return read_rows(line.split('\t') for line in path.read_text().splitlines()) if path.is_file() else {}

def matching(folder,source,target):
    entries=load(folder)
    result={}
    for src,dst in [('*','*'),('*',target),(source,'*'),(source,target)]:
        for (word,src_tag,dst_tag),(value,enabled) in entries.items():
            if enabled and (src_tag,dst_tag)==(src,dst):result[word]=value
    return result

def __getattr__(name):
    if name in ('GlossaryEditor',):
        import legacy_glossary_terms
        return getattr(legacy_glossary_terms, name)
    raise AttributeError(name)
