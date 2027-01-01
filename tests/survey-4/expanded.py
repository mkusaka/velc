"""Run alongside the unmodified survey-3 link helpers in a scratch directory."""
import csv
import os
from pathlib import Path
from statistics import median
import subprocess
import tempfile

here = Path(__file__).resolve().parent
legacy = here.parent / 'survey-3' / 'run.py'
helpers, marker, _ = legacy.read_text().partition('with tempfile.TemporaryDirectory() as work:')
assert marker
ns = {'__file__': str(legacy)}
exec(compile(helpers, legacy, 'exec'), ns)
run, compile_pair, link, root, libs, arch = (ns[k] for k in ('run', 'compile_pair', 'link', 'root', 'libs', 'arch'))

# Cross-object public families in the requested workloads; every other exported
# function is also covered at musl translation-unit granularity.
merged = '''sort:qsort qsort_r bsearch
allocation:malloc free calloc realloc reallocarray aligned_alloc posix_memalign memalign valloc pvalloc malloc_usable_size
buffered-input:getdelim getline fread fgets
buffered-output:fwrite fputs puts
wide-conversion:mbstowcs wcstombs mbsrtowcs wcsrtombs mbsnrtowcs wcsnrtombs
integer-parse:strtol strtoul strtoll strtoull strtoimax strtoumax
buffered-format:snprintf vsnprintf sprintf vsprintf
calendar:strftime strftime_l wcsftime mktime localtime localtime_r
control-env:getenv secure_getenv setenv unsetenv putenv clearenv
byte-span:strtok strtok_r strspn strcspn strpbrk
hash-table:hcreate hcreate_r hsearch hsearch_r hdestroy hdestroy_r
search-tree:tsearch tfind tdelete twalk tdestroy
thread-life:pthread_create pthread_join pthread_exit pthread_detach
conditions:pthread_cond_init pthread_cond_wait pthread_cond_timedwait pthread_cond_clockwait pthread_cond_signal pthread_cond_broadcast pthread_cond_destroy'''


def timing():
    compile_pair(here/'expanded.c')
    Path('files').mkdir()
    for i in range(64):
        Path(f'files/x{i:02}.c').touch()
    cpu = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    names = run('./v').splitlines()
    assert names == run('./m').splitlines() and len(names) == len(set(names)) and len(names) >= 50, names
    samples = {name: {'v': [], 'm': []} for name in names}
    print('EXP_CHECKED', arch, cpu, len(names))
    print('EXP_MACHINE', next(line.strip() for line in Path('/proc/cpuinfo').read_text().splitlines() if line.startswith(('model name', 'CPU part'))))
    reference = subprocess.run([libs[1]/'libc.so'], capture_output=True, text=True, timeout=10)
    version = next(line for line in (reference.stdout + reference.stderr).splitlines() if line.startswith('Version '))
    assert version == 'Version 1.2.6', version
    print('EXP_MUSL', version)
    for i in range(12):
        order = 'vm' if i % 2 == 0 else 'mv'
        for exe in order:
            rows = [r.split() for r in run('./'+exe,'time').splitlines()]
            assert [row[0] for row in rows] == names
            for case, total, count in rows:
                value = int(total)/int(count)
                assert value > .4, (case, exe, value)
                samples[case][exe].append(value)
    for case, pair in samples.items():
        v, m = pair['v'], pair['m']
        ratios = [a/b for a,b in zip(v,m)]
        deltas = [a-b for a,b in zip(v,m)]
        assert len(ratios) == 12
        print('EXP_NS', case, median(v), median(m), median(ratios), median(deltas),
              *(f'{a:.4f}/{b:.4f}' for a,b in zip(v,m)))
    os.sched_setaffinity(0, original_cpus)


def families():
    compile_pair('main.c')
    archives = [next(lib / a for a in ('libc.a', 'libvelc.a') if (lib/a).exists()) for lib in libs]
    exports = [{line.split()[-1] for line in run('nm','-g','--defined-only', archive).splitlines()
                if len(line.split()) >= 3} for archive in archives]
    static = set((root/'abi/musl/static.txt').read_text().split())
    with (root/'docs/porting/entries.tsv').open() as f:
        funcs = {r['function'] for r in csv.DictReader(f, delimiter='\t') if r['arch']==arch and r['kind']=='code'}
    common = static & funcs & set.intersection(*exports)
    with (root/'docs/porting/musl-map.tsv').open() as f:
        mapped = {r['musl source']: set(r['public names'].split()) & common for r in csv.DictReader(f, delimiter='\t')}
    families = {k: set(v.split()) & common for row in merged.splitlines() for k,v in [row.split(':')]}
    requested = set.union(*families.values())
    families.update({k:v-requested for k,v in mapped.items() if v-requested})
    uncovered = common-set.union(*families.values())
    families.update({'unmapped/'+s:{s} for s in uncovered})
    assert set.union(*families.values()) == common and all(families.values())
    print('FAMILY_COVERAGE', arch, len(common), len(families), 'unmapped', *sorted(uncovered))
    for name, names in sorted(families.items()):
        values = []
        for exe, lib, archive in zip('vm', libs, archives):
            run('gcc', '-static', '-no-pie', '-nostdlib', '-Wl,--build-id=none', '-o', exe,
                lib/'crt1.o','main.o', *('-Wl,--require-defined='+x for x in sorted(names)),
                '-Wl,--start-group',archive,'-lgcc','-lgcc_eh','-Wl,--end-group')
            values += list(map(int,run('size',exe).splitlines()[1].split()[:2]))
        v, m = sum(values[:2]), sum(values[2:])
        print('FAMILY', name, *values, round(v/m,6), v-m, ','.join(sorted(names)))
        if not name.startswith(('src/','unmapped/')) or name in {
            'src/regex/fnmatch', 'src/regex/glob', 'src/string/memmem', 'src/time/clock_gettime',
            'src/math/pow', 'src/math/exp', 'src/math/sin', 'src/math/hypot', 'src/math/log1pf'}:
            for exe in 'vm':
                symbols = []
                for row in reversed(run('nm','-SC','--size-sort',exe).splitlines()):
                    addr,size,kind,symbol = row.split(None,3)
                    if kind in 'TtWwRrDd' and addr not in {x[0] for x in symbols}:
                        symbols.append((addr,symbol,int(size,16)))
                print('FAMILY_TOP',name,exe,*(f'{symbol}:{size}' for _,symbol,size in symbols[:12]))


original_cpus = os.sched_getaffinity(0)
with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    os.environ.update(TZ='UTC0', LC_ALL='C')
    Path('main.c').write_text('int main(void) { return 0; }\n')
    timing()
    families()
print('EXP_DONE', arch)
