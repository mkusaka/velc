import hashlib,os,subprocess as sp,sys,tempfile
from pathlib import Path as P
cc,ref,provider,src=map(lambda z:P(z).resolve(),sys.argv[1:]);env={'LC_ALL':'C'}
def compile(args):sp.run([cc,*args],check=True)
def needed(p):
    return [x.split('[',1)[1].split(']',1)[0] for x in sp.check_output(['readelf','-dW',p],text=True).splitlines() if '(NEEDED)' in x]
def check(d,roots,edges,declared,ctors,bfs,state,old=False):
    n=len(edges);d.mkdir();away=d/'away';away.mkdir();libs=[d/f'libforest{i}.so' for i in range(n)]
    built=set()
    def build(i):
        child=edges[i];extra=[]
        if child is not None:
            if child not in built:build(child)
            extra=[f'-DCHILD={child}','-Wl,-rpath,$ORIGIN',f'-L{d}',f'-Wl,--no-as-needed,-l:{libs[child].name}']
        compile(['-std=c11','-O2','-fPIC','-shared',f'-DID={i}',src/'node.c',f'-Wl,-soname,{libs[i].name},-z,now,-z,relro',*extra,'-o',libs[i]])
        built.add(i)
    for i in range(n):
        if i not in built:build(i)
    app=d/'app';ccflags=[f'-Wl,--no-as-needed,-l:{libs[i].name}' for i in roots]
    compile(['-std=c11','-O2','-fPIE','-pie',f'-DN={n}',src/'app.c','-Wl,--export-dynamic,-z,now,-z,relro',f'-Wl,--dynamic-linker,{d}/owner','-Wl,-rpath,$ORIGIN',f'-Wl,-rpath-link,{d}',f'-L{d}',*ccflags,'-o',app])
    assert needed(app)==[libs[i].name for i in roots]+['libc.so']
    for i,p in enumerate(libs):assert needed(p)==([] if edges[i] is None else [libs[edges[i]].name])+['libc.so']
    sha=hashlib.sha256(app.read_bytes()).hexdigest()
    for who,so in [('musl',ref),('velc',provider)]:
        target=d/'owner';target.unlink(missing_ok=True);target.symlink_to(so)
        z=sp.run([app,ctors,bfs,state,*libs],cwd=away,env=env,capture_output=True,timeout=8)
        expect=(0,(ctors+':'+bfs+'|'+ctors[::-1].upper()).encode(),b'')
        if old and who=='velc':expect=(127,b'',b'')
        assert (z.returncode,z.stdout,z.stderr)==expect,(d.name,who,z.returncode,z.stdout,z.stderr,expect)
    assert hashlib.sha256(app.read_bytes()).hexdigest()==sha
    print(f'{d.name}: {declared} direct DT_NEEDED before libc; {n} distinct DSO owners, constructors {ctors}, scope {bfs}')
with tempfile.TemporaryDirectory() as td:
    t=P(td)
    check(t/'pair',[0,1],[None,None],2,'ab','ab','11')
    check(t/'reversed',[1,0],[None,None],2,'ba','ba','11')
    check(t/'shared',[0,1],[2,2,None],2,'cab','abc','221')
    check(t/'sharedrev',[1,0],[2,2,None],2,'cba','bac','221')
    check(t/'three',[0,1,3],[2,2,None,4,2],3,'cabed','abdce','22132')
    check(t/'eight',list(range(8)),[None]*8,8,'abcdefgh','abcdefgh','1'*8)
print('PASS startup forest: same genuine PIE, 2/3/8 direct providers, real shared descendants initialized once, breadth-first symbol/inode selection, reference DFS constructor/reverse destructor order')
