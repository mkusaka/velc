"""Run with the --musl, --velc and --verus directories of run.py table."""
import sys
import tempfile
from pathlib import Path

import run


# Only replace the target and corpus. Exercise the real engine, workers and table gate.
args = sys.argv[1:]
source = run.HERE
failures = []
LOST = 'velc restarted and its counters are lost'
for case, reason in [('T', LOST), ('P', LOST), ('A', LOST), ('K', 'unexpected musl interruption')]:
    with tempfile.TemporaryDirectory() as tmp:
        run.HERE = root = Path(tmp)
        for name in ('engine.c', 'worker.c', 'hooks.c', 'shared.h', 'fuzz.h'):
            (root / name).symlink_to(source / name)
        (root / 'targets').mkdir()
        (root / 'targets/regex.c').symlink_to(source / 'restarts.c')
        (root / 'corpus').mkdir()
        (root / 'corpus/regex.txt').write_text(case + '\n')
        run.TABLE = root / 'table.tsv'
        run.TABLE.write_bytes(b'untouched\n')
        sys.argv = [sys.argv[0], 'table', 'regex', *args, '--work', tmp, '--limit', '250']
        try:
            run.main()
        except SystemExit as ex:
            if str(ex) != f'regex: {reason}':
                raise
        else:
            failures.append(f'{case}: table did not refuse {reason}')
        if run.TABLE.read_bytes() != b'untouched\n':
            failures.append(f'{case}: table changed')
if failures:
    raise SystemExit('\n'.join(failures))
print('table unchanged after a transient musl timeout, also before and after a marked call, and a killed musl on an excluded input')
