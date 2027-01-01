#!/usr/bin/env bash
# Run from the repository root with tools/lab/work.sh command.
set -euo pipefail
survey=tests/survey-4
export LC_ALL=C TZ=UTC0
arch=$(uname -m)
if [[ $arch == aarch64 ]]; then
    exec > >(tee "$WORK/run/log/slice-gap-survey.log") 2>&1
fi
printf 'BASE %s\n' "$(git rev-parse HEAD^)"
printf 'HARNESS %s\n' "$(git rev-parse HEAD)"
gcc --version | head -n 1
lscpu | grep -E '^(Architecture|Model name|Vendor ID|Hypervisor vendor):'
version=$("$MUSL/lib/libc.so" 2>&1 || :)
grep -Fx 'Version 1.2.6' <<<"$version"
printf 'MUSL_ARCHIVE '; sha256sum "$MUSL/lib/libc.a" | cut -d' ' -f1
printf 'AFFINITY '; taskset -pc "$$"
# The first survey logs marginal quartiles only. Also emit its existing raw pairs
# for paired deltas and ratios; leave the archived program unchanged.
python3 -u - <<'PY'
from pathlib import Path
p = Path('tests/slice-survey/run.py').resolve()
s = p.read_text()
line = '        assert all(len(v) == 12 for v in data.values())'
assert s.count(line) == 1
s = s.replace(line, line + "\n        print('SEED_PAIR', case, *(f'{a:.7f}/{b:.7f}' for a, b in zip(data['v'], data['m'])))")
exec(compile(s, p, 'exec'), {'__file__': str(p)})
PY
printf 'SEED_DONE %s\n' "$arch"
python3 -u tests/survey-3/run.py
printf 'LEGACY_DONE %s\n' "$arch"
python3 -u "$survey/expanded.py"
