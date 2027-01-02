from pathlib import Path
import platform
import subprocess as sp
import sys

p,c = (Path(x) for x in sys.argv[1:3])
arch = platform.machine()
ignored = {'normal.o','verified.o','runtime-rustc.o','closure-main.o','hosted-fnmatch.o'}
old = {f.name for f in p.glob('*.o')}-ignored
new = {f.name for f in c.glob('*.o')}-ignored
assert old == new, (old-new,new-old)
changed = sorted(name for name in old if (p/name).read_bytes() != (c/name).read_bytes())
print('OBJECTS',arch,len(old),'matched',len(old)-len(changed),'changed',changed,flush=True)
assert set(changed) == ({'stdio.o','stdio-rustc.o'} if arch=='x86_64' else set())
if arch=='x86_64':
    for side in (p,c): assert (side/'stdio.o').read_bytes()==(side/'stdio-rustc.o').read_bytes()
paths = tuple(map(Path,sys.argv[3:5]))
for name in ('libvelc.a','libvelc-units.a','libc.so') if arch=='x86_64' else ('libc.a','libc.so'):
    a,b = [(x/name).read_bytes() for x in paths]
    print('PRODUCT',name,len(a),len(b),a==b,flush=True)
    if arch=='aarch64': assert a==b


def public(d):
    return sorted((r[3],r[4],r[5],r[7],r[2] if r[3]!='FUNC' else '-')
                  for l in sp.check_output(['readelf','-W','--dyn-syms',d/'libc.so'],text=True).splitlines()
                  if (r:=l.split()) and r[0].endswith(':') and len(r)>=8 and r[6]!='UND')


def coaddresses(d):
    groups = {}
    for l in sp.check_output(['readelf','-W','--dyn-syms',d/'libc.so'],text=True).splitlines():
        r = l.split()
        if len(r)>=8 and r[0].endswith(':') and r[6].isdigit():
            groups.setdefault((r[1],r[6]),set()).add(r[7])
    return {tuple(sorted(v)) for v in groups.values() if len(v)>1}


assert public(paths[0])==public(paths[1]), 'dynamic ABI changed'
a,b = map(coaddresses, paths)
assert a==b, (a-b,b-a)
print('DYNAMIC ABI',len(public(paths[1])),'exact types/bindings/visibility, data widths and co-address classes')
if arch == 'x86_64':
    args = [c/'libvelc-units.a',c/'ldso.o']
else:
    args = sorted(x for x in c.glob('*.o') if x.name not in ignored)
new=sp.check_output(['python3','verification/entries.py',arch,'--print',*args],text=True).splitlines()
old=[l for l in Path('docs/porting/entries.tsv').read_text().splitlines()[1:] if l.split('\t')[1]==arch]
for tag,x,y in (('ENTRY-OLD',old,new),('ENTRY-NEW',new,old)):
    for row in sorted(set(x)-set(y)):
        if row.split('\t')[2]=='stdio': print(tag,row,flush=True)
