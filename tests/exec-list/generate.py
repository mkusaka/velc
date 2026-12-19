"""Bounded synthetic argument calls exercising the actual variadic SysV C ABI."""
import sys
from pathlib import Path
ns=[0,1,2,3,4,5,7,14,15,16,31,64,256,1024]
src=[]
for kind,fn in enumerate(['execl','execle','execlp']):
    for n in ns:
        a=', '.join(f'"argument-{j}"' for j in range(n))
        tail=(','+a if a else '')+', (char*)0'+(', env' if kind==1 else '')
        src.append(f'__attribute__((noinline)) static int case_{kind}_{n}(const char *name,char **env){{(void)env;return {fn}(name,"owned-image"{tail});}}')
src.append('static int generated(int k,int n,const char*name,char **env){switch(k*2048+n){')
for k in range(3):
    for n in ns:src.append(f'case {k*2048+n}:return case_{k}_{n}(name,env);')
src.append('default:return -1;}}')
src.append('static const int counts[]={'+','.join(map(str,ns))+'};')
Path(sys.argv[1]).write_text('\n'.join(src)+'\n')
