"""Measure the x86 scanf size attribution for the narrow float object only."""
import os
from pathlib import Path
import re
import subprocess as sp
import tempfile

musl = Path(os.environ['MUSL']).resolve()
sdk = Path(os.environ['SDK']).resolve()
cc = ['gcc', '-O2', '-fno-builtin', '-fno-pie', '-fno-stack-protector',
      '-nostdinc', '-isystem', str(musl / 'include')]
group = 'getc fgets fread getline fscanf'.split()


def run(*args):
    return sp.check_output(args, text=True)


with tempfile.TemporaryDirectory() as work:
    os.chdir(work)
    Path('main.c').write_text('int main(void) { return 0; }\n')
    Path('control.c').write_text('''#include <stddef.h>
#include <stdint.h>
__attribute__((visibility("hidden")))
size_t __velc_scan_float(const unsigned char *s, size_t len, _Bool d,
                         _Bool narrow, uint64_t *out) {
    (void)s; (void)d; (void)narrow;
    *out = 0;
    return len;
}
''')
    Path('probe.c').write_text('''#include <stdio.h>
int main(int argc, char **argv) {
    (void)argv;
    int i = -1;
    double x = -1;
    char suffix = 0;
    if (fscanf(stdin, "%d %lf%c", &i, &x, &suffix) != 3) return 1;
    if (i != 7 || suffix != '!') return 2;
    return argc > 1 ? x != 0 : !(x > 1 && x < 2);
}
''')
    for name in ('main', 'control', 'probe'):
        run(*cc, '-c', f'{name}.c', '-o', f'{name}.o')
    for name, lib, archive, control in (
        ('base', sdk, 'libvelc.a', []),
        ('without_scan_float', sdk, 'libvelc.a', ['control.o']),
        ('musl', musl / 'lib', 'libc.a', []),
    ):
        for fixture, roots in (('main', group), ('probe', [])):
            out = f'{name}-{fixture}'
            run('gcc', '-static', '-no-pie', '-nostdlib', '-Wl,--build-id=none',
                f'-Wl,-Map={out}.map', '-o', out, lib / 'crt1.o', f'{fixture}.o',
                *control, *[f'-Wl,-u,{n}' for n in roots], '-Wl,--start-group',
                lib / archive, '-lgcc', '-lgcc_eh', '-Wl,--end-group')
        symbols = run('nm', '-C', f'{name}-main')
        if name != 'musl':
            assert bool(re.search(r'float_parse::conversion_rational', symbols)) == (not control)
            assert ' __velc_scan_float80\n' in symbols
        sections = run('size', f'{name}-main').splitlines()[1].split()[:3]
        print('NARROW-ATTRIBUTION', name, 'text/data/bss', *sections, flush=True)
        args = [f'./{name}-probe'] + (['control'] if control else [])
        sp.run(args, input=b'7 1.23456789012345678901234567890123456789!\n', check=True)
        if control:
            assert sp.run(args[:1], input=b'7 1.23456789012345678901234567890123456789!\n').returncode == 1
    print('PASS size attribution: the narrow conversion drops; wide conversion and integer scan stay live')
