#!/usr/bin/env python3
"""One deterministic set of ordinary expressions for both static fixture arms."""
import hashlib
import json
import random
from pathlib import Path
import sys

dest=Path(sys.argv[1]); rng=random.Random(13807771)
def integer(): return str(rng.choice([0,1,2,3,10,21,100,4294967296,1000000000000])),0
def tree(d):
    if d==0:
        return ('n',0) if rng.randrange(2) else integer()
    tag=rng.randrange(6)
    if tag==0:
        s,r=tree(d-1); return '(!'+s+')',r+1
    if tag==1:
        c,cr=tree(d-1); a,ar=tree(d-1); b,br=tree(d-1)
        return '('+c+'?'+a+':'+b+')',cr+ar+br+1
    a,ar=tree(d-1)
    op=rng.choice(['||','&&','==','!=','>','<','>=','<=','+','-','*','%','/'])
    if op in ('%','/'): b,br=str(rng.randrange(1,17)),0
    else: b,br=tree(d-1)
    return '('+a+op+b+')',ar+br+1

# Selected unparenthesized grouping and realistic multilingual rules.
parts=[
 ('n != 1',1),('n > 1',1),('n%10==1 && n%100!=11 ? 0 : 1',6),
 ('n==1 ? 0 : n==2 ? 1 : 2',4),('n>=2 && n<=4 ? 1 : 2',4),
 ('n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2',18),
 ('n + 2 * 3',2),('n - 13 - 5 + n * 3 / 7 - 8',6),
 ('n + n > n == n - n < n ? n / (n || !!!n) : 0 - n',12),
 ('0 || 1 && 2 == n < 3 + 4 * 5',6), ('1 ? 0 : 1 ? 2 : 3',2),
 ('0 ? 1 ? 2 : 3 : 4',2), ('50 / 5 / 2',2), ('n > 1 >= 2',2),
 ('n\t+\r1\f*\v2\n',2),('00000000000000000000000000000',0),
 ('('*32+'n'+')'*32,0),('!'*97+'n',97),('n '+'+ 1 '*130,130),
 ('n?1:'*64+'2',64),('1?'+('0?'*32)+'1'+(':2'*32)+':3',33),
]
# Establish independent handwritten operation counts from a separate token
# pattern, not from the Rust parser's result.
import re
pattern=re.compile(r'!=|==|<=|>=|&&|\|\||[?!+*/%<>-]')
for item,(s,k) in enumerate(parts):
    ops=len(pattern.findall(s))
    if ops!=k: print('operation-count review:',item,k,ops,file=sys.stderr);sys.exit(2)
parts += [tree(rng.randrange(1,6)) for _ in range(140)]
parts=[((' '+s+' ; ignored suffix' if i%3==0 else s+';'),k) for i,(s,k) in enumerate(parts)]
def quote(s, rust):
    end=[]
    for c in s:
        a=ord(c)
        if 32<=a<127 and c not in ('"', '\\'): end.append(c)
        elif rust: end.append(f'\\x{a:02x}')
        else: end.append(f'\\{a:03o}')
    return '"'+''.join(end)+'"'
(dest/'cases.rs').write_text('static CASES: &[&[u8]] = &[\n'+''.join('    b'+quote(s,True)+',\n' for s,_ in parts)+'];\n')
(dest/'cases.h').write_text('static const struct row cases[] = {\n'+''.join('    {'+quote(s,False)+', '+str(s.index(';')+1)+', '+str(k)+'},\n' for s,k in parts)+'};\n')
(dest/'case_manifest.json').write_text(json.dumps([{'index':i,'text':s,'consumed':s.index(';')+1,'reductions':k} for i,(s,k) in enumerate(parts)],indent=2)+'\n')
print(f'{len(parts)} ordinary expression fixtures')
