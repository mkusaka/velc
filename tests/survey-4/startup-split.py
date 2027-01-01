"""Native x86-64 static startup: wait4 accounting and a separate entry-to-main probe."""
import os
from pathlib import Path
import resource
from shutil import which
import struct
import subprocess
import sys
import tempfile
from time import perf_counter_ns

velc, musl, base = map(lambda x: Path(x).resolve(), sys.argv[1:])
arch = os.uname().machine
assert arch in ('x86_64','aarch64')
cpu = max(os.sched_getaffinity(0))
os.sched_setaffinity(0, {cpu})
env = {'LC_ALL': 'C', 'TZ': 'UTC0'}
lib = musl / 'lib'


def run(*args):
    return subprocess.check_output(args, text=True, timeout=90)


def link(exe, owner, source, pad, probe=False):
    crt = owner / 'crt1.o'
    parts = [crt, source, *pad]
    if probe:
        crt = 'crt-' + exe + '.o'
        run('objcopy', '--redefine-sym', '_start=probe_real_start', owner/'crt1.o', crt)
        parts = [crt, 'entry.o', source, *pad]
    archive = next(owner / a for a in ('libc.a', 'libvelc.a') if (owner / a).exists())
    run('gcc', '-static', '-no-pie', '-nostdlib', '-Wl,--build-id=none', '-Wl,-Map='+exe+'.map', '-o', exe,
        *parts, '-Wl,--start-group', archive, '-lgcc', '-lgcc_eh', '-Wl,--end-group')
    assert f'LOAD {archive}' in Path(exe+'.map').read_text()
    ph = run('readelf', '-lW', exe)
    assert not any(s in ph for s in ('INTERP', 'DYNAMIC'))
    for row in ph.splitlines():
        if row.lstrip().startswith('TLS '): print('START_TLS', exe, row.strip())


def wall(exe, count, accounted):
    own = resource.getrusage(resource.RUSAGE_SELF)
    spawn_wait = [0,0,0,0]
    start = perf_counter_ns()
    for _ in range(count):
        s = perf_counter_ns()
        pid = os.posix_spawn(exe, ['empty'], env)
        after = perf_counter_ns()
        if accounted:
            waited, status, child = os.wait4(pid, 0)
            spawn_wait[2] += child.ru_utime * 1e9
            spawn_wait[3] += child.ru_stime * 1e9
        else:
            waited, status = os.waitpid(pid, 0)
        end = perf_counter_ns()
        assert (waited,status) == (pid,0)
        spawn_wait[0] += after-s
        spawn_wait[1] += end-after
    full = perf_counter_ns()-start
    now = resource.getrusage(resource.RUSAGE_SELF)
    parent = (now.ru_utime + now.ru_stime - own.ru_utime - own.ru_stime)*1e9
    return tuple(v/count for v in (full,*spawn_wait,parent,full-sum(spawn_wait[2:])-parent))


def cycles(exe,count):
    total=0
    for _ in range(count):
        read, write = os.pipe()
        try:
            pid = os.posix_spawn(exe, ['probe'], env, file_actions=[(os.POSIX_SPAWN_DUP2,write,1)])
        finally:
            os.close(write)
        try:
            assert os.waitpid(pid,0)==(pid,0)
            data=os.read(read,17)
            assert len(data)==16
            delta,rate=struct.unpack('=QQ',data)
            if rate: rates.add(rate)
            assert 0<delta<10**8
            total+=delta
        finally:
            os.close(read)
    return total/count


print('START_MACHINE',arch,cpu)
print(next((line for line in run('lscpu').splitlines() if 'Model name:' in line), 'Model name unavailable'))
rates=set()
print(run('sha256sum', *(d/a for d in (base, velc, lib) for a in ('libc.a','libvelc.a') if (d/a).exists())))
with tempfile.TemporaryDirectory() as tmp:
    os.chdir(tmp)
    Path('empty.c').write_text('int main(void) { return 0; }\n')
    Path('measure.c').write_text('''#include <stdint.h>
#include <unistd.h>
extern uint64_t probe_start;
#ifdef EXPLICIT_TLS
_Thread_local volatile uint64_t init = 17;
_Thread_local volatile uint64_t zero[64];
#endif
int main(void) {
#ifdef __aarch64__
    uint64_t stop;
    __asm__ volatile("isb; mrs %0, cntvct_el0" : "=r"(stop) :: "memory");
#else
    uint32_t lo, hi;
    __asm__ volatile("lfence; rdtsc" : "=a"(lo), "=d"(hi) :: "memory");
    uint64_t stop = (uint64_t)hi<<32 | lo;
#endif
    uint64_t rate=0;
#ifdef __aarch64__
    __asm__ volatile("mrs %0, cntfrq_el0" : "=r"(rate));
#endif
    uint64_t result[2] = {stop-probe_start, rate};
#ifdef EXPLICIT_TLS
    if (init!=17 || zero[63]!=0) return 2;
#endif
    return write(1, result, sizeof result) != sizeof result;
}
''')
    Path('entry.S').write_text('''.bss
.p2align 3
.globl probe_start
probe_start: .zero 8
.text
.globl _start
_start:
    isb
    mrs x9, cntvct_el0
    adrp x10, probe_start
    str x9, [x10, :lo12:probe_start]
    b probe_real_start
.section .note.GNU-stack,"",%progbits
''' if arch=='aarch64' else '''.bss
.p2align 3
.globl probe_start
probe_start: .zero 8
.text
.globl _start
_start:
    push %rdx
    lfence
    rdtsc
    mov %eax, probe_start(%rip)
    mov %edx, probe_start+4(%rip)
    pop %rdx
    jmp probe_real_start
.section .note.GNU-stack,"",@progbits
''')
    for stem in ('empty','measure','tls'):
        obj = stem+'.o'
        src = ('measure.c' if stem=='tls' else stem+'.c')
        run('gcc','-O2','-fno-builtin','-fno-stack-protector','-fno-pie','-nostdinc','-isystem',musl/'include',
            *(['-DEXPLICIT_TLS'] if stem=='tls' else []),'-c',src,'-o',obj)
    run('gcc','-c','entry.S','-o','entry.o')
    names='abcm'
    owners=(base,base,velc,lib)
    for padding in (0,112):
        pad=[]
        if padding:
            Path('pad.S').write_text(f'.text\n.space {padding}\n.section .note.GNU-stack,""\n')
            run('gcc','-c','pad.S','-o','pad.o'); pad=['pad.o']
        for stem in ('empty','measure','tls'):
            for name, owner in zip(names,owners):
                link(stem+name,owner,stem+'.o',pad,stem!='empty')
            for side in 'ab':
                run('objcopy','--strip-all',stem+side,stem+side+'.stripped')
            assert Path(stem+'a.stripped').read_bytes()==Path(stem+'b.stripped').read_bytes(), stem
        print('START_ELF',padding,run('size','emptya','emptyc','emptym').strip())
        for name in ('emptya','emptyc','emptym'):
            for line in run('nm','-nSC',name).splitlines():
                if any(k in line for k in ('init_tls','populate_at','__libc_start_main','__init_tp','__velc_start')):
                    print('START_SYMBOL',padding,name,line)
        for i in range(20):
            order=''.join(names[(i+j)%4] for j in (0,1,3,2))
            for side in order:
                print('START_WALL',padding,i,side,*[round(n,2) for n in wall('./empty'+side,192,True)],flush=True)
            for side in order:
                print('START_WAITPID',padding,i,side,round(wall('./empty'+side,192,False)[0],2),flush=True)
            for stem in ('measure','tls'):
                for side in order:
                    print('START_MAIN',padding,i,side,stem,round(cycles('./'+stem+side,64),2),flush=True)
    trace = which('strace')
    if trace:
        for exe in ('emptya','emptyc','emptym','tlsa','tlsc','tlsm'):
            traced='trace=mmap,set_tid_address,set_robust_list'+(',arch_prctl' if arch=='x86_64' else '')
            result=subprocess.run([trace,'-qq','-e',traced,'./'+exe],
                                  stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True,check=True,timeout=10)
            for line in result.stderr.splitlines(): print('START_SYSCALL',exe,line)
    else:
        print('START_SYSCALL unavailable')
assert len(rates)==(1 if arch=='aarch64' else 0)
print('START_COUNTER', 'cntvct Hz ' + str(next(iter(rates))) if rates else 'TSC cycles')
print('START_DONE')
