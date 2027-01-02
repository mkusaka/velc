#!/usr/bin/env python3
"""Native static footprint: identical caller object, both archives and layouts."""
from bisect import bisect_right
from collections import Counter, defaultdict
import json
import os
from pathlib import Path
import re
import subprocess as sp
import sys
import tempfile

HEADERS = '''#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <iconv.h>
#include <langinfo.h>
#include <locale.h>
#include <math.h>
#include <netdb.h>
#include <arpa/inet.h>
#include <pthread.h>
#include <regex.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>
'''
CMP = 'static int cmp(const void *a,const void *b){return *(const int*)a-*(const int*)b;}'
CASES = {
    'empty': ('', 'return 0;', '', b''),
    'hello': ('', 'return puts("hello") < 0;', 'puts', b'hello\n'),
    'printf': ('', 'return printf("v=%d\\n", 7) != 4;', 'printf', b'v=7\n'),
    'snprintf': ('', 'char b[32]; return snprintf(b,sizeof b,"%.1f",1.5)!=3 || b[0]!=\'1\' || b[2]!=\'5\';', 'snprintf', b''),
    'fscanf': ('', 'int v; double d; return fscanf(stdin,"%d %lf",&v,&d)!=2 || v!=7 || d!=1.5;', 'fscanf', b''),
    'sscanf': ('', 'int v; double d; return sscanf("7 1.5","%d %lf",&v,&d)!=2 || v!=7 || d!=1.5;', 'sscanf', b''),
    'strtol': ('', 'char *e; return strtol("-123!",&e,10)!=-123 || *e!=\'!\';', 'strtol', b''),
    'strtod': ('', 'char *e; return strtod("1.5!",&e)!=1.5 || *e!=\'!\';', 'strtod', b''),
    'strtold': ('', 'char *e; return strtold("0x1.8p+0!",&e)!=1.5L || *e!=\'!\';', 'strtold', b''),
    'wcstod': ('', 'wchar_t *e; return wcstod(L"1.5!",&e)!=1.5 || *e!=L\'!\';', 'wcstod', b''),
    'malloc/free': ('', 'int *a=malloc(sizeof *a); if(!a)return 1; *(volatile int*)a=1; free(a); return 0;', 'malloc free', b''),
    'realloc': ('', 'int *a=malloc(sizeof *a); if(!a)return 1; *(volatile int*)a=7; int *b=realloc(a,128); if(!b){free(a);return 2;} int ok=*(volatile int*)b==7; free(b); return !ok;', 'realloc', b''),
    'posix_memalign': ('', 'void *p=0; if(posix_memalign(&p,64,128))return 1; int ok=(__UINTPTR_TYPE__)p%64==0; free(p);return !ok;', 'posix_memalign', b''),
    'fopen/fgets': ('', 'FILE *f=fopen("input","r"); if(!f)return 1; char b[8]; int ok=fgets(b,sizeof b,f)&&b[0]==\'x\'&&b[1]==\'\\n\'; return fclose(f)||!ok;', 'fopen fgets', b''),
    'fopen/fputs': ('', 'FILE *f=fopen("output","w"); if(!f)return 1; int r=fputs("x\\n",f); return fclose(f)||r<0;', 'fopen fputs', b''),
    'qsort': (CMP, 'int x[]={3,1,2};qsort(x,3,sizeof *x,cmp);return x[0]!=1||x[1]!=2||x[2]!=3;', 'qsort', b''),
    'bsearch': (CMP, 'int x[]={1,2,3},k=2;return bsearch(&k,x,3,sizeof *x,cmp)!=x+1;', 'bsearch', b''),
    'getenv': ('', 'const char *v=getenv("FIXTURE");return !v||v[0]!=\'x\'||v[1];', 'getenv', b''),
    'clock_gettime': ('', 'struct timespec t;return clock_gettime(CLOCK_MONOTONIC,&t)||t.tv_nsec<0||t.tv_nsec>=1000000000L;', 'clock_gettime', b''),
    'time': ('', 'time_t bound=0; time_t result=time(&bound); return result<=0||result!=bound;', 'time', b''),
    'strftime': ('', 'struct tm t={.tm_year=124,.tm_mon=0,.tm_mday=2}; char b[32];return strftime(b,sizeof b,"%Y-%m-%d",&t)!=10||b[3]!=\'4\'||b[9]!=\'2\';', 'strftime', b''),
    'localtime': ('', 'time_t t=0;struct tm out;return !localtime_r(&t,&out)||out.tm_year!=70||out.tm_hour!=0;', 'localtime_r', b''),
    'pthread_create/join': ('static void *worker(void *p){return p;}', 'pthread_t t;void *r=0;int x;return pthread_create(&t,0,worker,&x)||pthread_join(t,&r)||r!=&x;', 'pthread_create pthread_join', b''),
    'pthread_mutex': ('', 'pthread_mutex_t m=PTHREAD_MUTEX_INITIALIZER;return pthread_mutex_lock(&m)||pthread_mutex_unlock(&m)||pthread_mutex_destroy(&m);', 'pthread_mutex_lock pthread_mutex_unlock', b''),
    'getaddrinfo': ('', 'struct addrinfo h={.ai_family=AF_INET,.ai_socktype=SOCK_STREAM,.ai_flags=AI_NUMERICHOST|AI_NUMERICSERV},*r; if(getaddrinfo("127.0.0.1","80",&h,&r))return 1;int ok=r->ai_family==AF_INET&&r->ai_socktype==SOCK_STREAM;freeaddrinfo(r);return !ok;', 'getaddrinfo freeaddrinfo', b''),
    'inet_pton': ('', 'unsigned char b[16];return inet_pton(AF_INET6,"::1",b)!=1||b[15]!=1;', 'inet_pton', b''),
    'regex': ('', 'regex_t r;regmatch_t m[2];if(regcomp(&r,"^(a+)$",REG_EXTENDED))return 1;int ok=!regexec(&r,"aaa",2,m,0)&&m[1].rm_so==0&&m[1].rm_eo==3;regfree(&r);return !ok;', 'regcomp regexec regfree', b''),
    'locale': ('', 'if(!setlocale(LC_ALL,"C"))return 1;const struct lconv *p=localeconv();return !p||p->decimal_point[0]!=\'.\';', 'setlocale localeconv', b''),
    'mbrtowc': ('', 'mbstate_t s={0}; wchar_t c;return mbrtowc(&c,"z",1,&s)!=1||c!=L\'z\';', 'mbrtowc', b''),
    'iconv': ('', 'iconv_t c=iconv_open("UTF-8","UTF-8");char in[]="z",out[4],*i=in,*o=out;size_t a=1,b=4;if(c==(iconv_t)-1)return 1;size_t r=iconv(c,&i,&a,&o,&b);return iconv_close(c)||r||a||b!=3||out[0]!=\'z\';', 'iconv_open iconv iconv_close', b''),
    'memcpy': ('', 'char a[4]="abc",b[4];return memcpy(b,a,4)!=b||b[2]!=\'c\';', 'memcpy', b''),
    'strstr': ('', 'const char a[]="xyabcd";return strstr(a,"abc")!=a+2;', 'strstr', b''),
    'sqrt': ('', 'return sqrt(4.0)!=2.0;', 'sqrt', b''),
    'exp': ('', 'double d=exp(1.0);return !(d>2.718&&d<2.719);', 'exp', b''),
    'log': ('', 'double d=log(2.0);return !(d>0.693&&d<0.694);', 'log', b''),
    'pow': ('', 'return pow(2.0,3.0)!=8.0;', 'pow', b''),
    'sin': ('', 'double d=sin(0.5);return !(d>0.479&&d<0.480);', 'sin', b''),
    'atan2': ('', 'double d=atan2(1.0,1.0);return !(d>0.785&&d<0.786);', 'atan2', b''),
    'hypot': ('', 'return hypot(3.0,4.0)!=5.0;', 'hypot', b''),
    'erf': ('', 'double d=erf(1.0);return !(d>0.842&&d<0.843);', 'erf', b''),
    'tgamma': ('', 'double d=tgamma(5.0);return !(d>23.999&&d<24.001);', 'tgamma', b''),
    'jn': ('', 'double d=jn(0,1.0);return !(d>0.765&&d<0.766);', 'jn', b''),
    'tanl': ('', 'long double d=tanl(0.5L);return !(d>0.546L&&d<0.547L);', 'tanl', b''),
    'fenv': ('', 'int r=fegetround();return r!=FE_TONEAREST||fesetround(FE_DOWNWARD)||fegetround()!=FE_DOWNWARD||fesetround(r);', 'fegetround fesetround', b''),
}
assert len(CASES) == 44
BUCKETS = ('text', 'rodata', 'data', 'bss')
HEADER = re.compile(r'^\s*\[\s*\d+\]\s+(\S+)\s+(\S+)\s+[a-fA-F0-9]+\s+[a-fA-F0-9]+\s+([a-fA-F0-9]+)\s+[a-fA-F0-9]+\s+(\S+)\s+\d+\s+\d+\s+\d+\s*$')
CONTRIBUTION = re.compile(r'^\s+(?:\S+\s+)?(0x[0-9a-fA-F]+)\s+(0x[0-9a-fA-F]+)(?:\s+(\S+))?(?:\s.*)?$')
ARCHIVE = re.compile(r'([^/]+\.a)\(([^)]+)\)')


def run(*args, **kwargs):
    return sp.check_output([str(a) for a in args], timeout=40, **kwargs)


def elf_sections(s):
    section = {}
    for l in s.splitlines():
        m = HEADER.match(l)
        if not m:
            continue
        name, kind, size, flags = m.groups()
        if 'A' not in flags:
            continue
        bucket = 'bss' if kind == 'NOBITS' else 'text' if 'X' in flags else 'data' if 'W' in flags else 'rodata'
        section[name] = (bucket, int(size, 16))
    assert section.get('.text', ('', 0))[0] == 'text', s
    return section


def unit(member):
    return member.removesuffix('.o').removesuffix('.lo').split('-', 1)[0]


def link_map(s, sections, archive):
    top = None
    buckets = defaultdict(Counter)
    padding = Counter()
    providers = defaultdict(set)
    reasons = defaultdict(set)
    head, rest = s.split('Linker script and memory map', 1)
    pull = None
    for l in head.splitlines():
        if 'Archive member included' in l or l.startswith('Discarded input sections'):
            pull = None
        elif l and not l[0].isspace():
            a = ARCHIVE.search(l)
            pull = a[2] if a and a[1] == archive else None
        elif pull and (r := re.search(r'\(([^()]+)\)\s*$', l)):
            p = ARCHIVE.search(l)
            reasons[unit(pull)].add((unit(p[2]) if p else Path(l.strip().split()[0]).name, r[1]))
            pull = None
    for l in rest.splitlines():
        if l.startswith('.'):
            top = l.split()[0]
        if top not in sections:
            continue
        m = CONTRIBUTION.match(l)
        if m and int(m[2], 16):
            b = sections[top][0]
            n = int(m[2], 16)
            if l.lstrip().startswith('*fill*'):
                padding[b] += n
            elif a := ARCHIVE.search(m[3] or ''):
                key = unit(a[2]) if a[1] == archive else a[1]
                buckets[key][b] += n
    for l in s.splitlines():
        if l.startswith('LOAD '):
            p = l.removeprefix('LOAD ')
            if p.endswith(('.a','.o')):
                providers[Path(p).name].add(Path(p).resolve())
    return buckets, padding, reasons, providers


def linked_symbols(tag, path, sections):
    out = None
    members = []
    for l in path.read_text().split('Linker script and memory map',1)[1].splitlines():
        if l.startswith('.'):
            out = l.split()[0]
        m = CONTRIBUTION.match(l)
        if out not in sections or not m or not m[3] or not (a:=ARCHIVE.search(m[3])):
            continue
        start,n = int(m[1],16),int(m[2],16)
        if n:
            members.append((start,start+n,a[2]))
    members.sort()
    starts = [a for a,_,_ in members]
    groups = defaultdict(list)
    seen = set()
    for l in reversed(run('nm','-SC','--defined-only','--size-sort',tag,text=True).splitlines()):
        t = l.split(maxsplit=3)
        if len(t)!=4:
            continue
        where,n = int(t[0],16),int(t[1],16)
        if (where,n) in seen:
            continue
        seen.add((where,n))
        i = bisect_right(starts,where)-1
        owner = members[i][2] if i>=0 and where+n<=members[i][1] else '-'
        groups[t[2].lower()].append([n,owner,t[3]])
    return {k:v[:48] for k,v in groups.items()}


def self_test():
    sec = elf_sections('  [ 1] .text PROGBITS 00004000 001000 000010 00 AX 0 0 16\n'
                       '  [ 2] .bss NOBITS 00005000 002000 000008 00 WA 0 0 4\n'
                       '  [ 3] .debug_line PROGBITS 00000000 003000 000010 00 0 0 1')
    assert sec == {'.text': ('text',16), '.bss': ('bss',8)}
    s = ('Archive member included to satisfy reference by file (symbol)\n\n'
         '/tmp/libvelc.a(stdio-printf.o)\n              fixture.o (printf)\n'
         'Linker script and memory map\nLOAD /tmp/libvelc.a\n'
         '.text                  0x4000 0x10\n'
         ' .text.foo             0x4000 0x08 /tmp/libvelc.a(stdio-printf.o)\n'
         ' *fill*                0x4008 0x02\n'
         ' .text.bar             0x400a 0x06 /tmp/libvelc.a(stdio-bar.o)\n'
         '.bss                   0x5000 0x08\n .bss                  0x5000 0x08 /tmp/libvelc.a(stdio-bss.o)\n')
    by, pad, why, provider = link_map(s, sec, 'libvelc.a')
    assert by['stdio']==Counter(text=14,bss=8) and pad['text']==2
    assert why['stdio']=={('fixture.o','printf')} and provider['libvelc.a']=={Path('/tmp/libvelc.a').resolve()}


def measure():
    musl = Path(os.environ['MUSL']).resolve()
    sdk = Path(os.environ['SDK']).resolve()
    if (sdk/'lib/crt1.o').exists():
        sdk /= 'lib'
    arch = os.uname().machine
    assert arch in ('x86_64','aarch64')
    providers = {'velc': (sdk, 'libvelc.a' if (sdk/'libvelc.a').exists() else 'libc.a'),
                 'musl': (musl/'lib', 'libc.a')}
    gcc = os.environ.get('CC','gcc')
    extras = [Path(run(gcc, '-print-file-name='+lib, text=True).strip()) for lib in ('libgcc.a','libgcc_eh.a')]
    assert all(p.is_file() for p in extras), extras
    include = run(gcc,'-print-file-name=include',text=True).strip()
    env = {'LC_ALL':'C','TZ':'UTC0','FIXTURE':'x'}
    args = [gcc,'-std=c11','-O2','-fno-builtin','-fno-lto','-fno-pie','-fno-stack-protector',
            '-Wall','-Wextra','-Werror','-nostdinc','-isystem',musl/'include','-isystem',include]
    layouts = {'default': (), 'alternate': ('--sort-section=name','--section-start=.text=0x402020')}
    os.sched_setaffinity(0,{max(os.sched_getaffinity(0))})
    only = os.environ.get('LINK_SIZE_ONLY','').split()
    print('SURVEY',arch,'musl-1.2.6',run('ld','--version',text=True).splitlines()[0], flush=True)
    with tempfile.TemporaryDirectory() as tmp:
        os.chdir(tmp)
        Path('input').write_bytes(b'x\n')
        for i,(name,(helpers,body,roots,stdout)) in enumerate(CASES.items()):
            if only and name not in only:
                continue
            Path('program.c').write_text(HEADERS+helpers+'\nint main(void){'+body+'}\n')
            run(*args,'-c','program.c','-o','program.o')
            undefined = {l.split()[-1] for l in run('nm','-u','program.o',text=True).splitlines()}
            assert set(roots.split()) <= undefined, (name, undefined, roots)
            for layout,flags in layouts.items():
                for who,(d,a) in providers.items():
                    tag = f'case{i}-{layout}-{who}'
                    run('ld','-static','--build-id=none','-z','noexecstack',*flags,'-Map',tag+'.map',
                        '-o',tag,d/'crt1.o','program.o','--start-group',d/a,*extras,'--end-group')
                    assert 'INTERP' not in run('readelf','-lW',tag,text=True)
                    sections = elf_sections(run('readelf','-SW',tag,text=True))
                    by,pad,why,loaded = link_map(Path(tag+'.map').read_text(),sections,a)
                    assert set().union(*(loaded.get(k,set()) for k in ('libvelc.a','libc.a'))) == {(d/a).resolve()}, (tag, loaded)
                    assert loaded['crt1.o'] == {(d/'crt1.o').resolve()}, (tag, loaded)
                    assert by, tag
                    result = run('./'+tag,env=env,input=b'7 1.5\n')
                    assert result == stdout, (name, who, layout, result)
                    if name == 'fopen/fputs':
                        assert Path('output').read_bytes()==b'x\n'
                        Path('output').unlink()
                    size = Counter()
                    for b,n in sections.values():
                        size[b] += n
                    alloc_unwind = sum(n for k,(_,n) in sections.items() if k.startswith(('.eh_frame','.gcc_except_table','.ARM.ex','.__exidx')))
                    summary = {u: {'bytes': list(map(c.get, BUCKETS, (0,)*4)), 'pull': sorted(why[u])[:10]} for u,c in by.items()}
                    print('LINKSIZE',json.dumps(dict(cpu=arch,case=name,layout=layout,which=who,roots=roots,
                        size=[size[k] for k in BUCKETS],pad=[pad[k] for k in BUCKETS],unwind=alloc_unwind,
                        map=summary,file=Path(tag).stat().st_size),separators=(',',':')),flush=True)
                    if os.environ.get('LINK_SIZE_DETAIL')=='1':
                        print('LINKDETAIL',json.dumps(dict(cpu=arch,case=name,layout=layout,which=who,
                          buckets=linked_symbols(tag,Path(tag+'.map'),sections)),separators=(',',':')),flush=True)
    print('PASS link size survey: static providers, real caller roots and result witnesses confirmed', flush=True)


if __name__ == '__main__':
    self_test()
    if sys.argv[1:] != ['--self-test']:
        measure()
