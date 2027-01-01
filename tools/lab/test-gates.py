#!/usr/bin/env python3
"""Exercise failed checks without a compiler, verifier or native Arm machine."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
from unittest.mock import patch

sys.dont_write_bytecode = True
sys.path[:0] = ['verification', 'tools/aarch64']
import bounded
import verify

with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    out = root / 'results'
    make = root / 'Makefile'
    run = [sys.executable, 'tools/lab/commands.py', tmp, out, '1']
    make.write_text('check: missing ok\nok:\n\ttrue\n')
    assert subprocess.run(run, capture_output=True).returncode
    make.write_text('check:\n\tfalse\n')
    out.write_text('{"false":{"code":0}}')
    assert not subprocess.run(run, env=dict(os.environ, CI='')).returncode
    assert subprocess.run(run, env=dict(os.environ, CI='true')).returncode
    assert json.loads(out.read_text())['false']['code'] == 1

    # Lose the marker after startup. Neither a later success nor another batch may mask it.
    stub = '''
uname() { echo 'Linux aarch64'; }
python3() {
    echo "$name"
    if [[ $name == "$fail" ]]; then ln -s missing/marker "$log/$name.failed"; return 3; fi
}
source tools/aarch64/check.sh "$1" "$1" "$1" "$2"
'''
    def arm(group, fail=''):
        return subprocess.run(['bash', '-c', stub, 'test', tmp, group],
                              env=dict(os.environ, fail=fail, JOBS='2')).returncode

    assert not arm('library') and not arm('apps')
    assert arm('library', 'build') and arm('library', 'sdk')
    assert arm('apps', 'lua-static') and arm('bounded', 'bounded')
    (root / 'log/bounded.log').unlink()
    (root / 'log/bounded.log').mkdir()
    assert arm('bounded')

    with patch.object(sys, 'argv', ['bounded', '--arch', 'aarch64', '--out', tmp, '--kani', tmp,
                                    '--vstd', tmp, 'thread_sync_extra::spin']), \
            patch.object(bounded.platform, 'system', return_value='Linux'), \
            patch.object(bounded.platform, 'machine', return_value='aarch64'), \
            patch.object(subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, bounded.VERSION)):
        for code in (-9, 0, 1):
            with patch.object(bounded, 'command', return_value=(code, '')):
                assert bounded.main()
    refusal = ('Failed Checks: assertion failed: CALLS[0][0] == number\n'
               ' File: "../../../verification/bounded/calls.rs", line 10, in bounded::calls::one_request\n')
    unrelated = refusal.replace('CALLS[0][0] == number', 'ERRNO == before')
    bounds = refusal.replace('assertion failed: CALLS[0][0] == number', 'array out of bounds')
    assert bounded.assertion_refused(refusal, bounded.NUMBER)
    assert not bounded.assertion_refused(refusal.replace('calls.rs', 'event.rs'), bounded.NUMBER)
    for failed in (unrelated, unrelated + bounds, bounds, 'resource limit'):
        assert not bounded.assertion_refused(failed, bounded.NUMBER)
    assert bounded.assertion_refused(unrelated + bounds + refusal, bounded.NUMBER)
    with patch.object(sys, 'argv', ['verify', '--out', tmp, '--verus', tmp]), \
            patch.object(verify.crates, 'of') as crates, patch.object(verify.build, 'units', return_value=[]):
        crates.return_value.make.return_value = 0
        for codes in ((-9, 0), (0, -9), (0, 0)):
            with patch.object(subprocess, 'run', side_effect=[subprocess.CompletedProcess([], c) for c in codes]) as scans:
                assert verify.main() == any(codes) and scans.call_count == 2

    bugs = Path('tests/musl-bugs')
    table = (bugs / 'cases.c').read_text().split('all[] = {')[1].split('};')[0]
    compare = (bugs / 'check.sh').read_text().split('paste velc.txt musl.txt\n')[1]
    for arch in ('x86_64', 'aarch64'):
        active = [line for line in table.splitlines() if arch == 'aarch64' or 'M27_quad' not in line]
        ids = re.findall(r'C\((M\d+(?:_\w+)?)\)', '\n'.join(active))
        assert len(ids) == len(set(ids)) == (66 if arch == 'aarch64' else 65)
        velc = ''.join(f'{i} right\n' for i in ids)
        # These cases agree with musl on binary80, not on AArch64 binary128.
        agree = {'M27_long', 'M105_long', 'M106_long'} if arch == 'x86_64' else set()
        musl = ''.join(f'{i} {"right" if i in agree else "wrong signal 11"}\n' for i in ids)
        def check(v, m):
            (root / 'velc.txt').write_text(v)
            (root / 'musl.txt').write_text(m)
            return subprocess.run(['bash', '-euc', 'uname() { echo "$arch"; }\n' + compare], cwd=tmp,
                                  env=dict(os.environ, arch=arch, rows=str(Path('docs/porting/musl-differences.tsv').resolve())),
                                  capture_output=True).returncode

        assert not check(velc, musl)
        assert check(velc.replace('M27_users right\nM27_double', 'M27_double right\nM27_users'), musl)
        assert check(velc, musl.replace('M106_long', 'M106_double'))
        short = musl.replace('M104 wrong signal 11\n', '')
        assert check(velc, short) and check(velc.replace('M104 right\n', ''), short)
        assert check(velc.replace('M02 right\nM05', 'M05 right\nM02'), musl)
        assert check(velc, musl.replace('M02 wrong signal 11\nM05', 'M05 wrong signal 11\nM02'))
        assert check(velc.replace('right', 'wrong', 1), musl) and check(velc, musl.replace('wrong signal 11', 'right', 1))
print('PASS gate controls')
