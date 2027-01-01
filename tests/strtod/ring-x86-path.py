from collections import defaultdict
from pathlib import Path
import re
import subprocess
import sys


def layout(path):
    blob = Path(path).read_bytes()
    def elf(*flags):
        return subprocess.check_output(['readelf', '-W', *flags, path], text=True)
    sections, indices = {}, {}
    for n, name, offset, size in re.findall(r'^\s*\[\s*(\d+)\]\s+(\S+)\s+\S+\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)', elf('-S'), re.M):
        a, b = int(offset, 16), int(size, 16)
        sections[name] = blob[a:a+b]
        indices[n] = name
    symbols = {}
    for line in elf('-s').splitlines():
        f = line.split()
        if len(f) >= 8 and re.fullmatch(r'\d+:', f[0]) and f[6] in indices:
            symbols[f[7]] = indices[f[6]]
    rels = defaultdict(list)
    at = None
    for line in elf('-r').splitlines():
        if line.startswith('Relocation section '):
            at = line.split("'")[1].removeprefix('.rela')
        f = line.split()
        if len(f) >= 5 and f[2].startswith('R_X86_64_'):
            name = f[4]
            rels[at].append((f[0], f[2], symbols.get(name, name), *f[5:]))
    return sections, symbols, rels


def closure(p, roots):
    sections, symbols, rels = p
    todo = [symbols[x] for x in roots]
    seen = set()
    while todo:
        s = todo.pop()
        if s in seen or s not in sections:
            continue
        seen.add(s)
        todo.extend(r[2] for r in rels[s])
    return seen


old, new = list(map(layout, sys.argv[1:]))
for roots in [('__velc_scan_float',), ('strtod',), ('wcstod',), ('strtof',)]:
    a, b = closure(old, roots), closure(new, roots)
    changed = [s for s in sorted(a & b) if old[0][s] != new[0][s] or old[2][s] != new[2][s]]
    print(f'PATH {roots[0]} {len(a)} prior, {len(b)} draft, {len(changed)} shared differences')
    for s in changed:
        o, n = old[0][s], new[0][s]
        print('PATH-CHANGED', s, len(o), len(n), 'bytes_equal', o == n, 'relocs_equal', old[2][s] == new[2][s])
    for removed, added in ((a-b, b-a),):
        for s in sorted(removed): print('PATH-REMOVED', s, len(old[0][s]))
        for s in sorted(added): print('PATH-ADDED', s, len(new[0][s]))
PY