"""Stage the DNS header and endian helpers with their original module binding."""
import re
import subprocess
import sys
from pathlib import Path

exporter, destination = sys.argv[1:]
root = Path(__file__).resolve().parents[2] / 'crates/velc-net_unit/src'


def emit(path, names, *options):
    return subprocess.check_output([exporter, *options, path, *names], text=True)


def stage(template, source, output, expected):
    content = Path(__file__).with_name(template).read_text()
    content = content.replace('// model slice.get(usize)', Path(__file__).with_name('slice-get.rs.in').read_text())
    marker = re.compile(r'^// shipped (\w+)$', re.M)
    names = marker.findall(content)
    if names != expected:
        raise SystemExit(f'{template}: expected DNS source markers {expected}, got {names}')
    proof = marker.sub(lambda m: emit(source, [m[1]]).rstrip('\n'), content)
    output.write_text(proof)
    original = emit(source, names)
    if emit(output, names, '--prusti') != original:
        raise SystemExit('source mismatch: DNS field readers')
    return proof, names, original


dst = Path(destination)
stage('dns-wire.rs.in', root / 'wire.rs', dst.with_name('wire.rs'), ['decode16', 'decode32'])
proof, names, original = stage(
    'dns-fields.rs.in', root / 'wire_records.rs', dst, ['get16', 'get32', 'Header', 'header'],
)
control = 'Header{id,flags,counts:[a,b,c,d]}'
if proof.count(control) != 1:
    raise SystemExit('stale DNS header source control')
wrong = dst.with_suffix('.wrong.rs')
wrong.write_text(proof.replace(control, 'Header{id:flags,flags:id,counts:[a,b,c,d]}'))
if emit(wrong, names, '--prusti') == original:
    raise SystemExit('source check accepted swapped header fields')
wrong.unlink()
print('PASS DNS field functions match shipped text; swapped fields refused')
