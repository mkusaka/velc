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
pack = '\nfn pack ('
trusted_pack = '\n#[prusti_contracts::trusted]' + pack
if proof.count(pack) != 1:
    raise SystemExit('pack declaration anchor changed')
proof = proof.replace(pack, trusted_pack)
Path(output).write_text(proof)

original = emit(shipped, names)
comparison = Path(output).with_suffix('.comparison.rs')

def checked_items(text):
    if text.count(trusted_pack) != 1:
        raise SystemExit('expected precisely the separately verified pack boundary')
    comparison.write_text(text.replace(trusted_pack, pack))
    return emit(comparison, names, '--prusti')


if checked_items(Path(output).read_text()) != original:
    raise SystemExit('source mismatch: executable decoder and helpers')
if proof.count('i+=1;') != 1:
    raise SystemExit('stale decoder source control')
if checked_items(proof.replace('i+=1;', 'i+=2;')) == original:
    raise SystemExit('source check accepted a changed loop step')
comparison.unlink()
print('PASS checked decoder, helpers and data declarations match shipped Rust; changed loop step refused')
