"""Attach independent format-scanner contracts and check the executable text."""
import re
import subprocess
import sys
from pathlib import Path

exporter, output = sys.argv[1:]
files = {'scan_literal': 'format_grammar', 'width_digit': 'wide_scan'}


def emit(path, names, *options):
    return subprocess.check_output([exporter, *options, path, *names], text=True)


original = {name: emit(f'../../crates/velc-stdio/src/{file}.rs', [name])
            for name, file in files.items()}
template = Path(__file__).with_name('formats.rs.in').read_text()
proof = re.sub(r'^// shipped (\w+)$', lambda m: original[m[1]].rstrip('\n'), template, flags=re.M)
loop = re.compile(r'(\bloop\s*\{)')
if len(loop.findall(proof)) != 1:
    raise SystemExit('printf literal loop anchor changed')
invariants = (
    'i < text.0.len()',
    "forall(|k: usize| k < i ==> text.0[k] != b'%' && text.0[k] != 0)",
)
proof = loop.sub(lambda m: m[1] + ''.join(f'prusti_contracts::body_invariant!({i});'
                                           for i in invariants), proof)
path = Path(output)
path.write_text(proof)
expected = ''.join(original.values())
if emit(path, files, '--prusti') != expected:
    raise SystemExit('source mismatch: format readers')
mutant = path.with_suffix('.wrong.rs')
if proof.count('i+=1;') != 1:
    raise SystemExit('stale printf literal source control')
mutant.write_text(proof.replace('i+=1;', 'i+=2;'))
if emit(mutant, files, '--prusti') == expected:
    raise SystemExit('source comparison accepted a changed printf literal step')
mutant.unlink()
print('PASS printf literal and scanf width match shipped Rust; changed literal step refused')
