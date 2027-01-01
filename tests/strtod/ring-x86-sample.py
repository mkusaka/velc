from bisect import bisect_right
from collections import Counter
from pathlib import Path
import os
import struct
import subprocess as sp
import sys

os.sched_setaffinity(0, {max(os.sched_getaffinity(0))})
for exe in sys.argv[1:]:
    def run(*args):
        return sp.check_output(args)
    symbols = []
    for row in run('nm', '-nSC', exe).decode().splitlines():
        f = row.split(maxsplit=3)
        if len(f) == 4 and f[2] in 'TtWw':
            a, n = int(f[0], 16), int(f[1], 16)
            if n:
                symbols.append((a, n, f[3]))
    symbols.sort()
    addr = [a for a, _, _ in symbols]
    for mode in ('strtold', 'scan'):
        data = run(exe, mode)
        count = Counter()
        hot = Counter()
        for pc, in struct.iter_unpack('<Q', data):
            i = bisect_right(addr, pc)-1
            if i < 0 or not addr[i] <= pc < addr[i]+symbols[i][1]:
                count['unresolved'] += 1
            else:
                name = symbols[i][2]
                count[name] += 1
                if any(s in name for s in ('normalize80', 'pack80', 'scale_up', 'scale_down', 'mul29', 'div_pass', 'decfloat')):
                    hot[pc] += 1
        assert sum(count.values()) == 2048
        for name, n in count.most_common(12):
            print(f'PROFILE {Path(exe).name} {mode} {n}/2048 {name}', flush=True)
        if hot:
            for pc, n in hot.most_common(8):
                dis = run('objdump', '-d', '--no-show-raw-insn', f'--start-address={pc}',
                          f'--stop-address={pc+32}', exe).decode()
                insns = [r.strip() for r in dis.splitlines() if '\t' in r][:5]
                print(f'PROFILE-IP {Path(exe).name} {mode} {n}/2048 ' + '; '.join(insns), flush=True)