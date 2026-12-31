#!/usr/bin/env python3
"""Concrete NUL-string witnesses for wctype and a64l Rust contracts."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import csv
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / 'tools/aarch64'), str(ROOT / 'tools')]
import build  # noqa: E402
import crates  # noqa: E402

PIN = 'fb5279106582f89d3b3124a4650f55c31780443c'
CASES = {
    'wctype': {name: (', core::ptr::null_mut()' if name.startswith('__') else '')
               for name in ('wctype', 'wctrans', '__wctype_l', '__wctrans_l')},
    'intparse': {'a64l': ' as *const core::ffi::c_char, Ghost(0int)'},
}


def witness(name, args, wrong=False):
    # The two-byte allocation proves the one-past address of the NUL byte is
    # representable, not just that the byte address itself is representable.
    source = f'''fn vacuity_{name.lstrip('_')}() {{
    broadcast use vstd::set_lib::range_set_properties;
    let (base, Tracked(raw), Tracked(right)) = vstd::raw_ptr::allocate(2, 1);
    let addr = base.addr();
    let ghost first = vstd::set::Set::range(addr as int, addr as int + 1);
    assert(first.subset_of(raw.dom()));
    let tracked (part, rest) = raw.split(first);
    let tracked mut slot = part.into_typed::<u8>(addr);
    vstd::raw_ptr::ptr_mut_write(base, Tracked(&mut slot), 0u8);
'''
    if wrong:
        source += '    proof { slot.is_nonnull(); }\n'
    source += f'''    let tracked mut map = vstd::map::Map::tracked_empty();
    proof {{ map.tracked_insert(0int, slot); }}
    let tracked mut cells = caller::Cells {{ map }};
'''
    if name != 'a64l' and not wrong:
        source += '''    proof {
        assert(caller::ends(cells, 0));
        let n = extent(cells);
        assert(caller::ends(cells, n));
        assert(cells.map[0].value() == 0);
        assert(n == 0);
    }
'''
    p = 'core::ptr::null::<u8>()' if wrong else 'base as *const u8'
    source += f'    let _ = unsafe {{ {name}({p}{args}, Tracked(&cells)) }};\n'
    if not wrong:
        source += '''    let tracked mut slot = cells.map.tracked_remove(0int);
    proof { slot.leak_contents(); }
    let tracked bytes = slot.into_raw().join(rest);
    vstd::raw_ptr::deallocate(base, 2, 1, Tracked(bytes), Tracked(right));
'''
    return source + '}\n'


def check(root, source, verus, opts, text, selector, dest, failure=None, expected=()):
    target = source.parents[1]
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        copy = Path(tmp)
        shutil.copyfile(ROOT / 'rust-toolchain.toml', copy / 'rust-toolchain.toml')
        shutil.copytree(ROOT / target, copy / target)
        (copy / source).write_text(text)
        cmd = [str(verus / 'verus'), '--num-threads', '1', '--verify-root', '--verify-function', selector,
               '--output-json', '--time-expanded', '--error-format=json', *opts, str(source)]
        run = subprocess.run(cmd, cwd=copy, env={**os.environ, 'VERUS_Z3_PATH': str(verus / 'z3')},
                             capture_output=True, text=True, timeout=40)
    dest.with_suffix('.json').write_text(run.stdout)
    dest.with_suffix('.log').write_text(run.stderr)
    report = json.loads(run.stdout)
    v = report['verification-results']
    if report['verus']['commit'] != PIN or v['encountered-vir-error'] or v['is-verifying-entire-crate']:
        raise ValueError(f'{dest.name}: wrong verifier or scope')
    if failure is None:
        entries = {f['def-path'] for g in report['times-ms']['smt']['smt-run-module-times']
                   for f in g['function-breakdown'] if f['success'] and f['def-path'].startswith('vacuity_')}
        if run.returncode or v['encountered-error'] or v['errors'] or not expected or entries != set(expected):
            raise ValueError(f'{dest.name}: witness inventory mismatch: {entries} {run.stderr[-2000:]}')
    else:
        message, line = failure
        errors = [e for s in run.stderr.splitlines() if s.startswith('{')
                  if (e := json.loads(s)).get('level') == 'error' and e.get('spans')]
        if not (run.returncode and v['errors'] and errors and all(e['message'] == message and any(
            s['is_primary'] and s['file_name'] == str(source) and s['line_start'] == line
            for s in e['spans']) for e in errors)):
            raise ValueError(f'{dest.name}: {message} not at expected span: {run.stderr[-2000:]}')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--verus', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    args = p.parse_args()
    arch = platform.machine()
    if platform.system() != 'Linux' or arch not in ('x86_64', 'aarch64'):
        raise SystemExit('native Linux required')
    verus, out = args.verus.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    wanted = {name: unit for unit, funcs in CASES.items() for name in funcs}
    with (ROOT / 'docs/porting/proof-map.tsv').open() as f:
        seen = {r['function']: r['unit'] for r in csv.DictReader(f, delimiter='\t') if r['arch'] == arch
                and r['function'] in wanted and r['safety'] == 'proven by Verus'}
    if seen != wanted:
        raise SystemExit(f'proof-map mismatch: {seen}')
    started = time.monotonic()
    units = {row[0]: row for row in build.units(None)}
    flags = [f for f in build.FLAGS if not f.startswith('--error-format=') and
             (arch == 'aarch64' or f not in ('-Ctarget-feature=-outline-atomics', '-Cforce-unwind-tables=no'))]
    with tempfile.TemporaryDirectory(prefix='vacuity-cstring-') as tmp:
        work = Path(tmp)
        below = crates.of(ROOT, work / 'deps', verus)
        if below.make(lint=False):
            raise SystemExit('native imports did not verify')
        for unit, entries in CASES.items():
            _, src, crate, edition = units[unit]
            source = Path(src)
            text = (ROOT / source).read_text()
            opts = ['--crate-name', crate, '--edition', edition, *flags, *below.imports('verus')]
            prelude = text + '\nverus! {\n    global layout u8 is size == 1, align == 1;\n'
            expected = ['vacuity_' + n.lstrip('_') for n in entries]
            body = ''.join(witness(n, a) for n, a in entries.items())
            check(work, source, verus, opts, prelude + body + '}\n', 'vacuity_*', out / f'{unit}-witnesses',
                  expected=expected)
            name = 'a64l' if unit == 'intparse' else 'wctype'
            wrong = prelude + witness(name, entries[name], wrong=True) + '}\n'
            badline = 1 + wrong[:wrong.index(f'{name}(core::ptr::null', len(prelude))].count('\n')
            check(work, source, verus, opts, wrong, 'vacuity_' + name, out / f'{unit}-wrong-pointer',
                  ('precondition not satisfied', badline))

            def refuse(n):
                decl, = re.finditer(rf'^pub unsafe extern "C" fn {n}\(', text, re.M)
                body = text.index('\n{', decl.end())
                post = text.index('\n    ensures ', decl.end(), body) + len('\n    ensures ')
                mutant = text[:post] + '\n        false,\n        ' + text[post:]
                check(work, source, verus, opts, mutant, n, out / n,
                      ('postcondition not satisfied', 2 + text[:post].count('\n')))

            with ThreadPoolExecutor(4) as pool:
                list(pool.map(refuse, entries))
            print(f'{unit}: {len(entries)} witnesses; each false postcondition refused; wrong pointer refused', flush=True)
    print(f'{len(wanted)} concrete bodies audited in {time.monotonic()-started:.1f}s')


if __name__ == '__main__':
    main()
