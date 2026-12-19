"""Valid bounded startup graphs, using only compiler-created fixture objects."""
import hashlib,subprocess as sp,tempfile,sys
from pathlib import Path as P
cc,ref,own,source=[P(x).resolve() for x in sys.argv[1:]]
def run(a,**kw):return sp.run(a,check=True,**kw)
def needed(p):
    return [x.split('[',1)[1].split(']',1)[0] for x in sp.check_output(['readelf','-Wd',p],text=True).splitlines() if '(NEEDED)' in x]
def uniq(xs):return list(dict.fromkeys(xs))
def closure(roots,edges):
    v=uniq(roots)
    for i in v:
        for j in edges[i]:
            if j not in v:v.append(j)
    return v
def postorder(roots,edges):
    out=[]
    def visit(i):
        if i not in out:
            for j in edges[i]:visit(j)
            out.append(i)
    for i in roots:visit(i)
    return out
def case(d,edges,roots,ranked_weak=None):
    d.mkdir();(d/'away').mkdir();n=len(edges);libs=[f'libforest{i}.so' for i in range(n)]
    name=lambda i:chr(ord('a')+i)
    def symbols(i):
        ex='\n'.join(f'extern int value{j}(void);' for j in edges[i])
        rank='' if i==0 else f'int ranked_provider(void){{return {i};}}\n'
        if i==ranked_weak: rank='__attribute__((weak)) '+rank
        return '#include <unistd.h>\nextern void record(int);\n'+ex+f'\nint value{i}(void){{return 1'+''.join(f'+value{j}()' for j in edges[i])+ ';}\n'+rank+f'void graph_owner{i}(void){{}}\n'+f'int first_provider(void){{return {i};}}\nstatic int (*volatile indirect)(void)=first_provider;int which{i}(void){{return indirect();}}\n'+f'__attribute__((constructor)) static void begin(void){{record({i});}}\n__attribute__((destructor)) static void end(void){{char a={65+i};if(write(1,&a,1)!=1)_exit(77);}}\n'
    def mkargs(children):
        return ([] if not children else ['-Wl,-rpath,$ORIGIN',f'-L{d}',*[f'-Wl,--no-as-needed,-l:{libs[j]}' for j in children]])
    for i in postorder(roots,edges):
        p=d/f'n{i}.c';p.write_text(symbols(i));run([cc,'-O2','-fPIC','-shared',p,f'-Wl,-soname,{libs[i]},-z,now,-z,relro',*mkargs(edges[i]),'-o',d/libs[i]])
        assert needed(d/libs[i])==[libs[j] for j in edges[i]]+['libc.so']
        if ranked_weak is not None and i!=0:
            rows=[row.split() for row in sp.check_output(['readelf','--dyn-syms','-W',d/libs[i]],text=True).splitlines() if row.endswith(' ranked_provider')]
            assert len(rows)==1 and rows[0][3:6]==['FUNC','WEAK' if i==ranked_weak else 'GLOBAL','DEFAULT']
            assert rows[0][6].isdigit() and int(rows[0][6])>0
    bfs=closure(roots,edges);ctor=postorder(roots,edges);assert len(bfs)==n
    app=d/'app';run([cc,'-std=c11','-O2','-fPIE','-pie','-Wall','-Wextra','-Werror',source/'scope.c',f'-DN={n}','-Wl,--export-dynamic,-z,now,-z,relro',f'-Wl,--dynamic-linker,{d}/owner',f'-Wl,-rpath-link,{d}',*mkargs(roots),'-o',app])
    assert needed(app)==[libs[j] for j in roots]+['libc.so']
    count=lambda i:1+sum(count(j) for j in edges[i])
    expect=''.join(map(name,ctor))+':'+''.join(map(name,bfs))+'|'+''.join(name(i).upper() for i in reversed(ctor))
    immutable=[app]+[d/k for k in libs]
    initial=[hashlib.sha256(x.read_bytes()).digest() for x in immutable]
    for who,f in [('reference',ref),('candidate',own)]:
        l=d/'owner';l.unlink(missing_ok=True);l.symlink_to(f)
        z=sp.run([app,''.join(map(name,ctor)),''.join(map(name,bfs)),*[str(count(i)) for i in range(n)],*[str(sum(1<<j for j in closure([i],edges))) for i in range(n)],*[str(next((j for j in closure([i],edges) if j!=0),-1)) for i in range(n)],*[d/k for k in libs]],env={'LC_ALL':'C'},cwd=d/'away',capture_output=True,timeout=8)
        assert (z.returncode,z.stdout.decode(),z.stderr)==(0,expect,b''),(d.name,who,z.returncode,z.stdout,z.stderr,expect)
    assert [hashlib.sha256(x.read_bytes()).digest() for x in immutable]==initial
    print(d.name, 'initialization and breadth-first scope '+expect+'; all per-handle scopes/owners checked')
with tempfile.TemporaryDirectory() as td:
    d=P(td)
    case(d/'diamond',[[1,2],[3],[3],[]],[0])
    case(d/'siblings-reordered',[[2,1],[3],[3],[],[]],[0,4])
    case(d/'forked-grandchildren',[[1,2],[3,4],[4,5],[],[6],[],[],[]],[0,7])
    case(d/'eight',[[7,6,5,4,3,2,1],[],[],[],[],[],[],[]],[0])
    case(d/'weak-first-handle',[[1,2],[3],[3],[],[]],[0,4],ranked_weak=1)
    case(d/'strong-first-handle',[[2,1],[3],[3],[],[]],[0,4],ranked_weak=1)
print('PASS native plugin DAG: actual per-DSO multi-NEEDED, shared diamonds, first provider, qualified handle visibility, owned inodes and exactly-once initialization/finalization')
