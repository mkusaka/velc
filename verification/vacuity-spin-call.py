#!/usr/bin/env python3
"""Reach the verified x86 spin-unlock caller in an isolated native fixture."""
import argparse
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
UNIT = Path('crates/velc-thread_sync_extra/src/standalone.rs')
WRAPPER = '''
verus! {
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vacuity_spin_unlock_trial(p: *mut AtomicU32) -> (r: i32)
    requires seated(p, 4),
    ensures r == 0 || r == 16,
{
    let (a, Tracked(inv)) = unsafe { live_spin(p) };
    let Tracked(comer) = unsafe { seen::comer() };
    let tracked mut c = comer;
    let (got, Tracked(holder)) = spin_try(a, Tracked(inv), Tracked(&mut c.body.eyes));
    if !got {
        return 16;
    }
    let tracked held = holder.tracked_unwrap();
    assert(came(c) && has_spin(held, c.body.eyes, inv));
    pthread_spin_unlock(a, Tracked(inv), Tracked(held), Tracked(c))
}
}
'''
CALLER = '''
extern int pthread_spin_init(unsigned *, int);
extern int pthread_spin_lock(unsigned *);
extern int pthread_spin_unlock(unsigned *);
extern int vacuity_spin_unlock_trial(unsigned *);
int main(int argc, char **argv) {
    _Alignas(4) unsigned lock;
    if (pthread_spin_init(&lock, 0) != 0) return 4;
    if (argc != 1 && pthread_spin_lock(&lock) != 0) return 5;
    int r = vacuity_spin_unlock_trial(&lock);
    if (argc == 1) return r == 0 && lock == 0 ? 0 : 2;
    if (r != 16 || lock != 16) return 6;
    return pthread_spin_unlock(&lock) == 0 && lock == 0 ? 3 : 7;
}
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--verus', type=Path, required=True)
    parser.add_argument('--sdk', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ('Linux', 'x86_64'):
        raise SystemExit('native x86-64 Linux required')
    verus, sdk, out = (p.resolve() for p in (args.verus, args.sdk, args.out))
    out.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    support = runpy.run_path(str(ROOT / 'verification/vacuity-callers.py'))
    flags = [f for f in support['build'].FLAGS if not f.startswith('--error-format=')
             and f not in ('-Ctarget-feature=-outline-atomics', '-Cforce-unwind-tables=no')]

    with tempfile.TemporaryDirectory(prefix='spin-unlock-caller-') as tmp:
        work = Path(tmp)
        below = support['crates'].of(ROOT, work / 'deps', verus)
        if below.make(lint=False):
            raise SystemExit('native imports did not verify')
        shutil.copyfile(ROOT / 'rust-toolchain.toml', work / 'rust-toolchain.toml')
        shutil.copytree(ROOT / UNIT.parents[1], work / UNIT.parents[1])
        source = (ROOT / UNIT).read_text()
        (work / UNIT).write_text(source + WRAPPER)
        entry = 'vacuity_spin_unlock_trial'
        opts = ['--crate-name', 'velc_thread_sync_extra', '--edition', '2024', *flags, *below.imports('verus'), str(UNIT)]
        check = subprocess.run([
            str(verus / 'verus'), '--num-threads', '1', '--verify-root', '--verify-function', entry,
            '--compile', '--emit=obj=unit.o', '--output-json', '--time-expanded', *opts,
        ], cwd=work, env={**os.environ, 'VERUS_Z3_PATH': str(verus / 'z3')}, capture_output=True, text=True, timeout=50)
        (out / 'witness.log').write_text(check.stderr)
        (out / 'witness.json').write_text(check.stdout)
        if check.returncode:
            raise SystemExit(check.stderr[-3000:])
        report = json.loads(check.stdout)
        groups = report['times-ms']['smt']['smt-run-module-times']
        proved = {f['def-path'] for g in groups for f in g['function-breakdown'] if f['success']}
        result = report['verification-results']
        object_exists = (work / 'unit.o').is_file()
        # Timing rows also list skipped functions as successful. Require one
        # actual proof in the exact root-function focus selected above.
        if (report['verus']['commit'] != support['PIN'] or result['errors'] or result['is-verifying-entire-crate']
                or result['verified'] != 1 or entry not in proved or not object_exists):
            raise SystemExit(f'unexpected witness verification receipt: {result}, {sorted(proved)=}, {object_exists=}')
        mutant, line = support['false_post'](source, 'pthread_spin_unlock')
        support['check'](work, UNIT, verus, opts, mutant, 'pthread_spin_unlock', out / 'false-ensures',
                         failure=('postcondition not satisfied', line))
        (work / 'caller.c').write_text(CALLER)
        subprocess.run(['cc', '-O2', '-fno-builtin', '-fno-pie', '-fno-stack-protector',
                        '-c', 'caller.c', '-o', 'caller.o'], cwd=work, check=True, timeout=15)
        subprocess.run(['ld', '-static', '-z', 'noexecstack', '-o', 'witness', str(sdk / 'crt1.o'),
                        'caller.o', 'unit.o', str(sdk / 'libvelc.a')], cwd=work, check=True, timeout=25)
        for argv, expected in (([], 0), (['held'], 3)):
            result = subprocess.run([str(work / 'witness'), *argv], timeout=10)
            if result.returncode != expected:
                raise SystemExit(f'caller witness {argv or "free"}: unexpected status {result.returncode}')
    print(f'verified unlock precondition reached on native free spinlock; held control refused; '
          f'false postcondition refused; {time.monotonic()-start:.1f}s')


if __name__ == '__main__':
    main()
