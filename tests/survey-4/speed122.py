"""Replay step 111 and the extra speed matrix against two static archives."""
import importlib.util
from pathlib import Path
import sys

spec = importlib.util.spec_from_file_location('paired', Path(__file__).with_name('compare-paired.py'))
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('SPEED_MACHINE', p.arch, p.cpu)
print(p.run('lscpu'))
print(p.run('gcc', '--version').splitlines()[0])
print(p.run('sha256sum', p.musl / 'lib/libc.a').strip())
sets = (
    ('slice-survey', 'tests/slice-survey/bench.c', 81, False, False),
    ('survey-3', 'tests/survey-3/bench.c', 188, False, True),
    ('survey-4', 'tests/survey-4/expanded.c', 70, True, False),
    ('extra-122', 'tests/survey-4/speed122-extra.c', 149, True, False),
)
failed = []
for label, path, count, expand, start in sets:
    for pad in (0, 112):
        case = f'{label}-pad{pad}'
        try:
            p.timing(case, p.root / path, count, expand=expand, start=start, padding=pad)
        except Exception as exc:
            failed.append(case)
            print(f'SPEED_FAILED {case}: {type(exc).__name__}: {exc}', file=sys.stderr)
print('SPEED_DONE', p.arch, ' '.join(failed))
raise SystemExit(bool(failed))
