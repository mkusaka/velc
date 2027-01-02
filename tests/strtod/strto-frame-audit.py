from collections import Counter
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path('tools').resolve()))
from split_unit import Object, unwind


def symbol(o, s):
    owner = o.sections[s.shndx].name if 0 < s.shndx < len(o.sections) else s.shndx
    return s.name, s.bind, s.type, s.other, owner, s.value, s.size


def reloc(o, r):
    return r.offset, r.type, r.addend, symbol(o,o.symbols[r.symbol])


def payload(o):
    return Counter((s.name,s.type,s.flags,s.addr,s.size,s.align,s.entsize,s.data,
                    tuple(sorted(reloc(o,r) for r in o.relas[i])))
                   for i in o.content() for s in [o.sections[i]])


def symbols(o):
    return Counter(symbol(o,s) for s in o.symbols if s.bind != 0)


def frames(o):
    # The backlink depends on the record's position in the section.
    return Counter((o.sections[i].name, data[:4]+data[8:],
                    tuple(reloc(o,r) for r in rs), cie[0], tuple(reloc(o,r) for r in cie[1]))
                   for i, group in unwind(o).items() for data,rs,cie in group)


old,new = (Object(Path(f).read_bytes()) for f in sys.argv[1:3])
assert payload(old)==payload(new), 'allocated non-unwind bytes or their relocations changed'
assert symbols(old)==symbols(new), 'link symbol identity changed'
a,b=frames(old),frames(new)
needed={'.text.'+name for p in Path('crates/velc-strtod/src').glob('*.S')
        for name in re.findall(r'^(\w+):\n\s*\.cfi_startproc\b', p.read_text(), re.M)}
assert needed, 'failed to identify assembly CFI'
assert {r[0] for r in b}>=needed, 'missing explicit assembly frame'
assert not (b-a), 'remaining frame encodings or relocations changed'
assert needed.isdisjoint(r[0] for r in a-b), 'lost frame in an assembly section'
assert sum(b.values())<sum(a.values())
print('FRAME-AUDIT identical allocated non-unwind sections, relocations and link symbols;',
      f'{sum(a.values())}->{sum(b.values())} FDEs; {len(needed)} explicit assembly sections preserved')
