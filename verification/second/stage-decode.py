"""Attach the independent decoder proof to code lifted from the shipped file."""
import re
import subprocess
import sys
from pathlib import Path

exporter, shipped, output = sys.argv[1:]

def emit(path, names, *options):
    return subprocess.check_output([exporter, *options, path, *names], text=True)


template = Path(__file__).with_name('mb-decode.rs.in').read_text()
items = re.findall(r'^// shipped (\w+(?: \w+)*)$', template, re.M)
names = ' '.join(items).split()
if not names or len(set(names)) != len(names):
    raise SystemExit('missing or duplicate source markers')
proof = re.sub(r'^// shipped (\w+(?: \w+)*)$',
               lambda m: emit(shipped, m[1].split()).rstrip('\n'), template, flags=re.M)
head = re.compile(r'(while i<n&&p.left!=0\s*\{)')
if len(head.findall(proof)) != 1:
    raise SystemExit('decoder loop anchor changed')
invariant = (
    'prusti_contracts::body_invariant!(i <= n && i <= src.0.len());',
    'prusti_contracts::body_invariant!(i < src.0.len());',
    'prusti_contracts::body_invariant!(p.left != 0);',
    'prusti_contracts::body_invariant!(i <= 4 && (p.left as usize) <= 4-i);',
    'prusti_contracts::body_invariant!(p.left == 0 ==> i != 0);',
    'prusti_contracts::body_invariant!(n <= src.0.len() || (0 < src.0.len() && src.0[src.0.len()-1] == 0));',
)
# No new trivia in the Rust body: erasing the proof statements must recover
# the executable body byte for byte, including in the loop.
proof = head.sub(lambda m: m[1] + ''.join(invariant), proof)
pack_return = '\n w\n}'
if proof.count(pack_return) != 1:
    raise SystemExit('pack return anchor changed')
pack_hint = ''.join(
    f'prusti_contracts::prusti_assert!((({step}) & 0x80000000) == 0x80000000);'
    for step in ('c', 'c|n', 'w')
)
proof = proof.replace(pack_return, '\n ' + pack_hint + 'w\n}')
Path(output).write_text(proof)
original = emit(shipped, names)
if emit(output, names, '--prusti') != original:
    raise SystemExit('source mismatch: executable decoder and helpers')
wrong = Path(output).with_suffix('.wrong.rs')
if proof.count('i+=1;') != 1:
    raise SystemExit('stale decoder source control')
wrong.write_text(proof.replace('i+=1;', 'i+=2;'))
if emit(wrong, names, '--prusti') == original:
    raise SystemExit('source check accepted a changed loop step')
wrong.unlink()
print('PASS checked decoder, helpers and data declarations match shipped Rust; changed loop step refused')
