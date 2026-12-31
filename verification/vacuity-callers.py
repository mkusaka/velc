#!/usr/bin/env python3
"""Concrete Rust caller witnesses for selected proved exports."""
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
from vacuity_caller_fixtures import ALIASED, NO_POST, catalog, dispositions, gaps, latest, scalars  # noqa: E402

PIN = 'fb5279106582f89d3b3124a4650f55c31780443c'
SOURCE_DEPS = {'velc-aio': ('velc-gate',), 'velc-mb': ('velc-ffi',),
               'velc-stdio': ('velc-base', 'velc-ffi', 'velc-string')}
CASES = {
    'wctype': {name: (', core::ptr::null_mut()' if name.startswith('__') else '')
               for name in ('wctype', 'wctrans', '__wctype_l', '__wctrans_l')},
    'intparse': {'a64l': ' as *const core::ffi::c_char, Ghost(0int)'},
}
# Replace only the value returned by each newly proved entry, not its effects
# or its contract. False clauses alone would also fail for tautological posts.
ZERO_RESULT = {'__fsetlocking', 'mtx_init', 'pthread_spin_destroy', 'pthread_spin_init', 'grantpt'}
FIELD_RESULT = {
    'aio_error': ('0 <= r', 'visible_status(field.load(Acquire))',
                  '{ let _ = visible_status(field.load(Acquire)); -1 }'),
    'aio_return': ('r == result.value()',
                   '*ptr_ref(cb.with_addr(cb.addr() + RESULT_OFFSET) as *const isize, Tracked(result))',
                   'ptr_ref(cb.with_addr(cb.addr() + RESULT_OFFSET) as *const isize, Tracked(result)).wrapping_add(1)'),
    'pthread_mutex_init': (('r == mutex_disposition(attr_kind(a))', 'r != 0 ==> *final(slot) == *old(slot)'),
                           '0', '-1'),
    'rand': ('0 <= r <= i32::MAX', 'rng::rand(velc_lock::threads::MODE.threaded())',
             '{ let _ = rng::rand(velc_lock::threads::MODE.threaded()); -1 }'),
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


def check(root, source, verus, opts, text, selector, dest, module='', failure=None, expected=()):
    target = source.parents[1] if Path(opts[-1]).parents[1] == source.parents[1] else Path('crates')
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        copy = Path(tmp)
        shutil.copyfile(ROOT / 'rust-toolchain.toml', copy / 'rust-toolchain.toml')
        shutil.copytree(ROOT / target, copy / target)
        for dep in SOURCE_DEPS.get(target.name, ()):
            shutil.copytree(ROOT / 'crates' / dep, copy / 'crates' / dep)
        (copy / source).write_text(text)
        focus = ['--verify-only-module', module] if module else ['--verify-root']
        cmd = [str(verus / 'verus'), '--num-threads', '1', *focus, '--verify-function', selector,
               '--output-json', '--time-expanded', '--error-format=json', *opts]
        run = subprocess.run(cmd, cwd=copy, env={**os.environ, 'VERUS_Z3_PATH': str(verus / 'z3')},
                             capture_output=True, text=True, timeout=40)
    dest.with_suffix('.json').write_text(run.stdout)
    dest.with_suffix('.log').write_text(run.stderr)
    try:
        report = json.loads(run.stdout)
        v = report['verification-results']
    except (ValueError, KeyError) as error:
        raise ValueError(f'{dest.name}: no Verus receipt: {run.stderr[-2500:]}') from error
    if report['verus']['commit'] != PIN or v['encountered-vir-error'] or v['is-verifying-entire-crate']:
        raise ValueError(f'{dest.name}: wrong verifier or scope: {run.stderr[-2500:]}')
    if failure is None:
        entries = {f['def-path'] for g in report['times-ms']['smt']['smt-run-module-times']
                   for f in g['function-breakdown'] if f['success'] and f['def-path'].rsplit('::', 1)[-1].startswith('vacuity_')}
        if (run.returncode or v['encountered-error'] or v['errors'] or not expected
                or v['verified'] != len(expected) or entries != set(expected)):
            raise ValueError(f'{dest.name}: witness inventory mismatch: {entries} {run.stderr[-2000:]}')
    else:
        message, lines = failure
        lines = {lines} if isinstance(lines, int) else set(lines)
        errors = [e for s in run.stderr.splitlines() if s.startswith('{')
                  if (e := json.loads(s)).get('level') == 'error' and e.get('spans')]
        observed = [(e['message'], os.path.normpath(s['file_name']), s['line_start'])
                    for e in errors for s in e['spans'] if s['is_primary']]
        if not (run.returncode and v['errors'] and len(errors) == len(observed)
                and set(observed) == {(message, str(source), line) for line in lines}):
            raise ValueError(f'{dest.name}: {message} not at expected spans {sorted(lines)}: {run.stderr[-2000:]}')


def string_groups():
    for unit, entries in CASES.items():
        control = 'a64l' if unit == 'intparse' else 'wctype'
        yield unit, None, '', 'global layout u8 is size == 1, align == 1;', {
            n: (witness(n, a), witness(n, a, wrong=True) if n == control else '') for n, a in entries.items()}


def audit(work, unit, source, module, layout, entries, opts, verus, out):
    text = (ROOT / source).read_text()
    prelude = text + '\nverus! {\n' + layout + '\n'
    prefix = module + '::' if module else ''
    expected = [prefix + 'vacuity_' + n.lstrip('_') for n in entries]
    body = ''.join(good for good, _ in entries.values())
    tag = f'{unit}-{source.stem}'
    check(work, source, verus, opts, prelude + body + '}\n', 'vacuity_*', out / f'{tag}-witnesses',
          module=module, expected=expected)
    for name, (_, bad) in entries.items():
        if bad:
            line = 1 + (prelude + bad[:bad.index('    let _ = ')]).count('\n')
            check(work, source, verus, opts, prelude + bad + '}\n', 'vacuity_' + name.lstrip('_'),
                  out / f'{name}-wrong-caller', module=module, failure=('precondition not satisfied', line))

    results = entries.keys() & (ZERO_RESULT | FIELD_RESULT.keys())

    def refuse(n):
        mutant, line = false_post(text, n)
        check(work, source, verus, opts, mutant, n, out / n, module=module,
              failure=('postcondition not satisfied', line))
        if n in results:
            mutant, line = wrong_result(text, n)
            check(work, source, verus, opts, mutant, n, out / f'{n}-wrong-result', module=module,
                  failure=('postcondition not satisfied', line))

    with ThreadPoolExecutor(4) as pool:
        list(pool.map(refuse, entries))
    print(f'{tag}: {len(entries)} witnesses and false postconditions refused; '
          f'{sum(bool(bad) for _, bad in entries.values())} wrong callers refused; '
          f'{len(results)} wrong results refused', flush=True)


def header_bounds(text, name):
    decl, = re.finditer(rf'(?m)^\s*(?:pub(?:\([^\n)]*\))?\s+)?(?:unsafe\s+)?extern "C" fn {re.escape(name)}\(', text)
    tail = decl.end()
    same_line = text[tail:text.index('\n', tail)]
    brace = same_line.find('{')
    return tail, tail + brace if brace >= 0 else text.index('\n{', tail)


def wrong_result(text, name):
    post, good, bad = FIELD_RESULT.get(name, ('r == 0', '0', '-1'))
    tail, body = header_bounds(text, name)
    posts = (post,) if isinstance(post, str) else post
    lines = tuple(1 + text[:text.index(clause, tail, body)].count('\n') for clause in posts)
    end = text.index('\n}', body)
    if not text[body:end].endswith('\n    ' + good):
        raise ValueError(f'{name}: unexpected terminal result')
    return text[:end-len(good)] + bad + text[end:], lines


def false_post(text, name):
    tail, body = header_bounds(text, name)
    header = text[tail:body]
    spec = re.search(r'(?m)^ *(?:[^\n]+ )?ensures\b', header)
    if spec and name not in NO_POST:
        at = tail + spec.end()
        return text[:at] + '\n        false,\n        ' + text[at:].lstrip(), 2 + text[:at].count('\n')
    if spec or name not in NO_POST:
        raise ValueError(f'unexpected postcondition shape for {name}')
    later_clause = re.search(r'\n[ \t]+(?:opens_invariants|no_unwind)\b', header)
    at = tail + later_clause.start() if later_clause else body
    return text[:at] + '\n    ensures\n        false,\n' + text[at:], 3 + text[:at].count('\n')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--verus', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--group', choices=('strings', 'gaps', 'scalar', 'dispositions', 'catalog', 'latest'), default='strings')
    args = p.parse_args()
    arch = platform.machine()
    if platform.system() != 'Linux' or arch not in ('x86_64', 'aarch64'):
        raise SystemExit('native Linux required')
    verus, out = args.verus.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    groups = list(gaps(arch) if args.group == 'gaps' else {
        'strings': string_groups, 'scalar': scalars, 'dispositions': dispositions, 'catalog': catalog, 'latest': latest,
    }[args.group]())
    wanted = {export: unit for unit, _, _, _, funcs in groups for name in funcs
              for export in ALIASED.get(name, (name,))}
    with (ROOT / 'docs/porting/proof-map.tsv').open() as f:
        seen = {r['function']: r['unit'] for r in csv.DictReader(f, delimiter='\t') if r['arch'] == arch
                and r['function'] in wanted and r['safety'] == 'proven by Verus'}
    if seen != wanted:
        raise SystemExit(f'proof-map mismatch: {seen}')
    started = time.monotonic()
    units = {row[0]: row for row in build.units(None)}
    flags = [f for f in build.FLAGS if not f.startswith('--error-format=') and
             (arch == 'aarch64' or f not in ('-Ctarget-feature=-outline-atomics', '-Cforce-unwind-tables=no'))]
    with tempfile.TemporaryDirectory(prefix='vacuity-callers-') as tmp:
        work = Path(tmp)
        below = crates.of(ROOT, work / 'deps', verus)
        if below.make(lint=False):
            raise SystemExit('native imports did not verify')
        failed = []
        for unit, source, module, layout, entries in groups:
            local = unit.replace('_', '-')
            if local in below.uses:
                opts = [a for a in below.command(local, 'verus') if not a.startswith('--emit=')]
            else:
                _, src, crate, edition = units[unit]
                opts = ['--crate-name', crate, '--edition', edition, *flags, *below.imports('verus'), src]
            try:
                audit(work, unit, Path(source or opts[-1]), module, layout, entries, opts, verus, out)
            except (ValueError, subprocess.TimeoutExpired) as e:
                print(f'{unit}: {e}', file=sys.stderr, flush=True)
                failed.append(unit)
        below.imports('verus')
    total = sum(len(funcs) for _, _, _, _, funcs in groups)
    print(f'{len(groups)-len(failed)}/{len(groups)} groups audited (inventory: {total} bodies) '
          f'in {time.monotonic()-started:.1f}s')
    return bool(failed)


if __name__ == '__main__':
    raise SystemExit(main())
