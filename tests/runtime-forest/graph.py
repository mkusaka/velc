"""Normal compiler-produced, privately named shared objects. No ambient search."""
from pathlib import Path as P
import hashlib,os,shutil,subprocess as sp,sys,tempfile
cc,ref,own=map(lambda a:P(a).resolve(),sys.argv[1:])
def run(args):sp.run(args,capture_output=True,check=True)
def fold(edges,r,done,seq):
    if r in done:return
    done.add(r)
    for c in edges[r]:fold(edges,c,done,seq)
    seq.append(r)
def closure(edges,id):
    q=[id]
    for i in q:
        for j in edges[i]:
            if j not in q:q.append(j)
    return q
app=r'''
#define _GNU_SOURCE
#include <dlfcn.h>
#include <unistd.h>
#include <string.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <pthread.h>
#include <sys/mman.h>
static char seq[48]; static unsigned at;
void mark(int id){if(at==47)_exit(34);seq[at++]=(char)('a'+id);}
static void *must(void *p){if(!p){const char*s=dlerror();if(s)write(2,s,strlen(s));_exit(35);}return p;}
static void *worker(void*p){return dlopen((const char*)p,RTLD_NOW|RTLD_LOCAL);}
static void *guard_load(char*p){
 size_t pg=4096,sz=16384;char*m=mmap(NULL,sz+2*pg,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(m==MAP_FAILED||mprotect(m+pg,sz,PROT_READ|PROT_WRITE))_exit(37);
 pthread_attr_t a;pthread_t t;void*h=NULL;
 if(pthread_attr_init(&a)||pthread_attr_setstack(&a,m+pg,sz)||pthread_create(&t,&a,worker,p)||
  pthread_join(t,&h)||pthread_attr_destroy(&a)||munmap(m,sz+2*pg))_exit(38);
 return h;
}
int main(int argc,char **argv){
 if(argc<7)return 20;
 int n=atoi(argv[1]),pre=atoi(argv[2]),deny=atoi(argv[3]);const char*expect=argv[4],*masks=argv[5];
 if(argc!=6+n)return 21;
 int global=pre<=-2;
 if(global)pre=-pre-2;
 if(pre>=0)must(dlopen(argv[6+pre],RTLD_NOW|(global?RTLD_GLOBAL:RTLD_LOCAL)));
 if(pre<0&&!deny){
  const char*leaf=argv[6+n-1];char moved[4096];if(snprintf(moved,sizeof moved,"%s.away",leaf)<0||rename(leaf,moved))return 41;
  if(dlopen(argv[6],RTLD_NOW|RTLD_LOCAL)||!dlerror()||at||dlopen(argv[6],RTLD_NOLOAD|RTLD_NOW))return 42;
  if(rename(moved,leaf))return 43;
 }
 void *h=deny?dlopen(argv[6],RTLD_NOW|RTLD_LOCAL):guard_load(argv[6]);
 if(deny){if(h||!dlerror()||at)return 36;return 0;}
 must(h);if(strcmp(seq,expect))return 22;
 char which[20];
 for(int i=0;i<n;i++){
   snprintf(which,sizeof which,"selected%d",i);
   int(*sel)(void)=(int(*)(void))dlsym(h,which);
   if(!sel || sel()!=100+(global||i==pre?pre:0))return 44;
 }
 if(dlsym(RTLD_DEFAULT,"value0"))return 23;
 for(int i=0;i<n;i++){
  void *leaf=must(dlopen(argv[6+i],RTLD_NOW|RTLD_NOLOAD));
  for(int j=0;j<n;j++){
   char key[20];snprintf(key,sizeof key,"value%d",j);
   int(*f)(void)=(int(*)(void))dlsym(leaf,key);int has=masks[n*i+j]=='1';
   if((f!=NULL)!=has)return 24;
   if(has){Dl_info info;struct stat a,b;if(f()!=10+j || !dladdr((void*)f,&info)||stat(info.dli_fname,&a)||stat(argv[6+j],&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)return 25;}
  }
 }
 if(dlopen(argv[6],RTLD_NOW|RTLD_NOLOAD|RTLD_GLOBAL)!=h)return 26;
 for(int i=0;i<n;i++){char key[20];snprintf(key,sizeof key,"value%d",i);if(!dlsym(RTLD_DEFAULT,key))return 27;}
 if(write(1,seq,at)!=(ssize_t)at || write(1,"|",1)!=1)return 28;
 return 0;
}'''
def case(tmp,name,edges,pre=-1,overflow=False):
    d=tmp/name;d.mkdir();away=d/'work';away.mkdir();n=len(edges);(d/'app.c').write_text(app)
    libs=[d/f'libdg{i}.so' for i in range(n)];built=set()
    def build(i):
        if i in built:return
        for j in edges[i]:build(j)
        node=d/f'n{i}.c';node.write_text('#include <unistd.h>\nextern void mark(int);\n'+f'int value{i}(void){{return {10+i};}}\n'+''.join(f'extern int value{j}(void);\n' for j in edges[i])+f'int sum{i}(void){{return '+'+'.join([f'value{i}()']+[f'value{j}()' for j in edges[i]])+ ';}\n'+f'int common_provider(void){{return {100+i};}} static int(*volatile ptr)(void)=common_provider; int selected{i}(void){{return ptr();}}\n'+f'__attribute__((constructor))static void start(void){{mark({i});}}\n'+f'__attribute__((destructor))static void finish(void){{const char ch={65+i};if(write(1,&ch,1)!=1)_exit(33);}}\n')
        run([cc,'-O2','-std=c11','-shared','-fPIC',f'-Wl,-soname,{libs[i].name},-z,now,-z,relro','-Wl,-rpath,$ORIGIN',node,f'-L{d}','-Wl,--no-as-needed',*[f'-Wl,-l:{libs[j].name}' for j in edges[i]],'-o',libs[i]])
        needed=[x.split('[')[-1].split(']')[0] for x in sp.check_output(['readelf','-Wd',libs[i]],text=True).splitlines() if '(NEEDED)' in x]
        assert needed==[libs[j].name for j in edges[i]]+['libc.so'];built.add(i)
    build(0);assert len(built)==n
    run([cc,'-O2','-std=c11','-fPIE','-pie','-Wl,--export-dynamic,-z,now',f'-Wl,--dynamic-linker,{d}/owner',d/'app.c','-o',d/'app'])
    seq=[];done=set()
    if pre!=-1:fold(edges,pre if pre>=0 else -pre-2,done,seq)
    fold(edges,0,done,seq);order=''.join(chr(97+i) for i in seq)
    masks=''.join('1' if j in closure(edges,i) else '0' for i in range(n) for j in range(n))
    sha=hashlib.sha256((d/'app').read_bytes()).digest()
    for who,so in [('musl',ref),('velc',own)]:
        deny=overflow and who=='velc'
        l=d/'owner';l.unlink(missing_ok=True);l.symlink_to(so)
        args=[d/'app',str(n),str(pre),str(int(deny)),order,masks,*libs]
        p=sp.run(args,cwd=away,env={'LC_ALL':'C'},timeout=8,capture_output=True)
        result=b'' if deny else (order+'|'+order[::-1].upper()).encode()
        assert (p.returncode,p.stdout,p.stderr)==(0,result,b''),(name,who,p.returncode,p.stdout,p.stderr,result)
    assert hashlib.sha256((d/'app').read_bytes()).digest()==sha
    print(name,order)

reopen_app=r"""
#define _GNU_SOURCE
#include <dlfcn.h>
#include <link.h>
#include <stdio.h>
#include <sys/stat.h>
#include <string.h>
typedef int (*entry)(void);
static unsigned visits;
void reopen_ctor(void) { ++visits; }
static int missing_handle(const char *name) {
    dlerror();
    int same=dlopen(name,RTLD_NOW|RTLD_GLOBAL|RTLD_NOLOAD)==NULL;
    const char *err=dlerror();
    return same && err && strstr(err,"not already loaded") && !dlerror();
}
static int missing_symbol(const char *name) {
    dlerror();
    int absent=dlsym(RTLD_DEFAULT,name)==NULL;
    return absent && dlerror() && !dlerror();
}
static int same_owner(entry fn,const char *name) {
    Dl_info info;
    struct stat actual, expected;
    return fn && dladdr((void*)fn,&info) && stat(info.dli_fname,&actual)==0 &&
           stat(name,&expected)==0 && actual.st_dev==expected.st_dev && actual.st_ino==expected.st_ino;
}
int main(int argc,char **argv) {
    if(argc!=7)return 61;
    if(!missing_handle(argv[1]) || visits || !missing_symbol("reopen_entry"))return 62;
    void *other=dlopen(argv[5],RTLD_NOW|RTLD_LOCAL);
    if(!other || !dlsym(other,"reopen_unrelated") || !missing_symbol("reopen_unrelated"))return 63;
    void *h=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
    if(!h || visits!=1 || !missing_symbol("reopen_entry") || !missing_symbol("reopen_leaf"))return 64;
    entry f=(entry)dlsym(h,"reopen_entry"), leaf=(entry)dlsym(h,"reopen_leaf");
    if(!same_owner(f,argv[1]) || !same_owner(leaf,argv[4]) || f()!=73 || leaf()!=31)return 65;
    if(!missing_handle(argv[3]) || visits!=1 || !missing_symbol("reopen_entry") ||
       !missing_symbol("reopen_leaf"))return 66;
    if(dlopen(argv[2],RTLD_NOW|RTLD_LOCAL|RTLD_NOLOAD)!=h || visits!=1 ||
       !missing_symbol("reopen_entry") || !missing_symbol("reopen_leaf"))return 67;
    int flags=RTLD_NOW|RTLD_GLOBAL|(strcmp(argv[6],"noload")==0?RTLD_NOLOAD:0);
    if(dlopen(argv[2],flags)!=h || visits!=1 || dlsym(RTLD_DEFAULT,"reopen_entry")!=(void*)f ||
       dlsym(RTLD_DEFAULT,"reopen_leaf")!=(void*)leaf || !missing_symbol("reopen_unrelated"))return 68;
    if(dlopen(argv[1],RTLD_NOW|RTLD_LOCAL)!=h || visits!=1 ||
       dlsym(RTLD_DEFAULT,"reopen_entry")!=(void*)f || dlsym(RTLD_DEFAULT,"reopen_leaf")!=(void*)leaf ||
       !missing_symbol("reopen_unrelated"))return 69;
    if(dlclose(other))return 70;
    for(int i=0;i<4;i++)if(dlclose(h))return 71;
    puts("reopen: existing identity, scoped promotion, no constructor replay");
    return 0;
}
"""
def reopen_case(d):
    d.mkdir();away=d/'work';away.mkdir()
    src={'root':'extern void reopen_ctor(void); extern int reopen_leaf(void); int reopen_entry(void){return reopen_leaf()+42;} __attribute__((constructor)) static void run(void){reopen_ctor();}',
         'leaf':'int reopen_leaf(void){return 31;}','other':'int reopen_unrelated(void){return 22;}'}
    libs={name:d/f'libreopen_{name}.so' for name in src}
    for name in ('leaf','other','root'):
        c=d/f'{name}.c';c.write_text(src[name])
        args=[] if name!='root' else [f'-L{d}','-Wl,--no-as-needed,-l:libreopen_leaf.so']
        run([cc,'-std=c11','-O2','-fPIC','-shared','-Wl,-z,now,-z,relro,-rpath,$ORIGIN',
             f'-Wl,-soname,{libs[name].name}',c,*args,'-o',libs[name]])
    h=d/'alias.so';copy=d/'distinct.so';h.hardlink_to(libs['root']);shutil.copyfile(libs['root'],copy)
    assert h.samefile(libs['root']) and not copy.samefile(libs['root'])
    assert copy.read_bytes()==libs['root'].read_bytes() # same bytes and SONAME, different identity
    appsrc=d/'reopen.c';appsrc.write_text(reopen_app);ap=d/'app'
    run([cc,'-std=c11','-Wall','-Wextra','-Werror','-O2','-fPIE','-pie','-Wl,--export-dynamic,-z,now',
         f'-Wl,--dynamic-linker,{d}/owner',appsrc,'-o',ap])
    checked=[ap,h,copy,*libs.values()]
    signature=lambda:[hashlib.sha256(x.read_bytes()).digest() for x in checked]
    before=signature()
    for mode in ('noload','regular'):
        for who,so in [('musl',ref),('velc',own)]:
            l=d/'owner';l.unlink(missing_ok=True);l.symlink_to(so)
            p=sp.run([ap,libs['root'],h,copy,libs['leaf'],libs['other'],mode],cwd=away,env={'LC_ALL':'C'},timeout=8,capture_output=True)
            assert (p.returncode,p.stdout,p.stderr)==(0,b'reopen: existing identity, scoped promotion, no constructor replay\n',b''), (mode,who,p)
            assert signature()==before
        print('PASS normal alias promotion',mode)
    print('PASS owned NOLOAD/promotion: inode reuse, distinct equal SONAME, closure-only monotone visibility')
with tempfile.TemporaryDirectory() as tmp:
    d=P(tmp); g=[[1,2],[3],[3],[]]
    case(d,'diamond',g);case(d,'local-preloaded',g,3);case(d,'global-preloaded',g,-5)
    case(d,'branch-under-root',[[1],[2,3],[4],[4],[]])
    case(d,'reordered',[[2,1],[3],[3],[]])
    case(d,'multiple-shared',[[1,2,3],[4],[5,4],[5],[6,7],[6,7],[],[]])
    case(d,'nine-refused',[[1,2,3],[4],[5],[6],[7],[8],[],[],[]],overflow=True)
    reopen_case(d/'owned-reopen')
print('PASS runtime shared-object graph: genuine compiler-produced local and promoted graphs, exact handle closure and owner inodes, 4/5/8 shared libraries, constructor/destructor order and bounded refusal')
