"""Valid owned graph outside the implemented profile: explicit non-parity."""
from pathlib import Path as P
import subprocess as sp,tempfile,sys
cc,ref,owned,src=map(lambda p:P(p).resolve(),sys.argv[1:])
def ccx(args):sp.run([cc,*args],check=True)
with tempfile.TemporaryDirectory() as td:
    t=P(td);(t/'away').mkdir()
    app=t/'app.c';app.write_text('#include <unistd.h>\nvoid record(int x){(void)x;}\nint main(void){return write(1,"ran",3)!=3;}\n')
    def node(i,child=None):
        name=f'libforest{i}.so';suffix=[] if child is None else [f'-DCHILD={child}','-Wl,-rpath,$ORIGIN',f'-L{t}',f'-Wl,--no-as-needed,-l:libforest{child}.so']
        ccx(['-std=c11','-fPIC','-O2','-shared',f'-DID={i}',src/'node.c',f'-Wl,-soname,{name},-z,now',*suffix,'-o',t/name])
    def gate(label,roots,n):
        f=t/'app';ccx(['-O2','-fPIE','-pie','-Wl,--export-dynamic','-Wl,-rpath,$ORIGIN',f'-Wl,--dynamic-linker,{t}/owner',f'-Wl,-rpath-link,{t}',app,f'-L{t}',*[f'-Wl,--no-as-needed,-l:libforest{i}.so' for i in roots],'-o',f])
        for lib in (ref,owned):
            p=t/'owner';p.unlink(missing_ok=True);p.symlink_to(lib)
            z=sp.run([f],env={'LC_ALL':'C'},cwd=t/'away',capture_output=True,timeout=8)
            if lib==ref:assert z.returncode==0 and z.stdout.startswith(b'ran') and len(z.stdout)==3+n and not z.stderr,(label,z)
            else:assert (z.returncode,z.stdout,z.stderr)==(127,b'',b''),(label,z)
        print('reference accepted, candidate refused before callbacks:',label)
    for i in range(9):node(i)
    gate('nine direct objects',list(range(9)),9)
    for i in range(8):node(i,8)
    gate('eight roots plus one shared ninth object',list(range(8)),9)
    node(0);node(1,0);node(0,1);node(2)
    gate('cycle between two real libraries',[0,2],3)
