from pathlib import Path
import platform, subprocess as sp, sys, hashlib

p,c=(Path(x) for x in sys.argv[1:3]); arch=platform.machine()
ignored={'normal.o','verified.o','runtime-rustc.o','closure-main.o','hosted-fnmatch.o'}
old={f.name for f in p.glob('*.o')}-ignored
new={f.name for f in c.glob('*.o')}-ignored
assert old==new, (sorted(old-new),sorted(new-old))
changed=[]
for name in sorted(old):
    a=(p/name).read_bytes(); b=(c/name).read_bytes()
    if a!=b:
        changed.append(name)
        print('OBJECT-DIFF',name,len(a),len(b),hashlib.sha256(a).hexdigest(),hashlib.sha256(b).hexdigest(),flush=True)
print('OBJECTS',arch,len(old),'matched',len(old)-len(changed),'changed',changed,flush=True)
assert set(changed)==({'strtod.o','strtod-rustc.o'} if arch=='x86_64' else set())
if arch=='x86_64':
    for side in (p,c): assert (side/'strtod.o').read_bytes()==(side/'strtod-rustc.o').read_bytes()
for name in (('libvelc.a','libvelc-units.a','libc.so') if arch=='x86_64' else ('libc.a','libc.so')):
    a=(Path(sys.argv[3])/name).read_bytes(); b=(Path(sys.argv[4])/name).read_bytes()
    print('PRODUCT',name,'identical' if a==b else 'changed',len(a),len(b),flush=True)
    if arch=='aarch64': assert a==b
if arch=='x86_64':
    new=sp.check_output(['python3','verification/entries.py','x86_64','--print',str(c/'libvelc-units.a'),str(c/'ldso.o')],text=True).splitlines()
    old=[l for l in Path('docs/porting/entries.tsv').read_text().splitlines()[1:] if l.split('\t')[1]=='x86_64']
    for tag,x,y in (('ENTRY-OLD',old,new),('ENTRY-NEW',new,old)):
        for row in sorted(set(x)-set(y)): print(tag,row)
    for opt,file in (('--dyn-syms','libc.so'),):
        def public(side):
            return sorted([(r[3],r[4],r[5],r[7],r[2] if r[3]!='FUNC' else '-') for l in sp.check_output(['readelf','-W',opt,str(side/file)],text=True).splitlines() if (r:=l.split()) and r[0].endswith(':') and len(r)>=8 and r[6]!='UND'])
        assert public(p)==public(c),'dynamic ABI changed'
        print('DYNAMIC ABI',len(public(c)),'exact symbol types/bindings/visibility and data sizes')
