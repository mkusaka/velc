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
            symbols[f[7]] = (indices[f[6]], int(f[1], 16))
    rels = defaultdict(list)
    at = None
    for line in elf('-r').splitlines():
        if line.startswith('Relocation section '):
            at = line.split("'")[1].removeprefix('.rela')
        f = line.split()
        if len(f) >= 5 and f[2].startswith('R_X86_64_'):
            name = f[4]
            dst, value = symbols.get(name, (name, 0))
            off = (int(f[6], 16) * (1 if f[5] == '+' else -1)) if len(f) > 6 else 0
            rels[at].append((f[0], f[2], dst, off + value))
    return sections, symbols, rels


def closure(p, roots):
    sections, symbols, rels = p
    todo = [symbols[x][0] for x in roots]
    seen = set()
    while todo:
        s = todo.pop()
        if s in seen or s not in sections:
            continue
        seen.add(s)
        todo.extend(r[2] for r in rels[s])
    return seen


old, new = list(map(layout, sys.argv[1:]))
for label, (sections, _, rels) in (('prior',old),('draft',new)):
    for at, reloc in rels.items():
        for off, kind, dst, addend in reloc:
            if dst not in ('.rodata.cst8','.rodata.cst16'):
                continue
            pos = addend + (4 if kind == 'R_X86_64_PC32' else 0)
            data = sections[dst][pos:pos+int(dst[11:])]
            print('POOL',label,dst,pos,at,off,data.hex())
for roots in [('__velc_scan_float',), ('strtod',), ('wcstod',), ('strtof',)]:
    a, b = closure(old, roots), closure(new, roots)
    changed = [s for s in sorted(a & b) if old[0][s] != new[0][s] or old[2][s] != new[2][s]]
    print(f'PATH {roots[0]} {len(a)} prior, {len(b)} draft, {len(changed)} shared differences')
    for s in changed:
        o, n = old[0][s], new[0][s]
        print('PATH-CHANGED', s, len(o), len(n), 'bytes_equal', o == n, 'relocs_equal', old[2][s] == new[2][s])
        if not s.startswith('.text') or o != n:
            continue
        for x, y in zip(old[2][s], new[2][s]):
            if x != y:
                def const(obj, rel):
                    _, kind, dst, off = rel
                    if not dst.startswith('.rodata'):
                        return None
                    pos = off + (4 if kind == 'R_X86_64_PC32' else 0)
                    return obj[0][dst][pos:pos+16].hex()
                print('PATH-RELOC', x, y, const(old, x), const(new, y))
    for s in sorted(a-b): print('PATH-REMOVED', s, len(old[0][s]))
    for s in sorted(b-a): print('PATH-ADDED', s, len(new[0][s]))