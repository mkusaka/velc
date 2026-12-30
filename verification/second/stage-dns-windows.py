"""Stage the fixed-window helpers for the DNS parser from their defining files."""
import re
import subprocess
import sys
from pathlib import Path

exporter, destination = sys.argv[1:]
root = Path(__file__).resolve().parents[2] / 'crates/velc-net_unit/src'
template = Path(__file__).with_name('dns-windows.rs.in').read_text()
marker = re.compile(r'^// shipped (wire_names|wire_records) (\w+)$', re.M)
items = marker.findall(template)
names = [name for _, name in items]
if len(items) != 5 or len(set(names)) != len(items):
    raise SystemExit('missing or ambiguous DNS source marker')


def emit(path, names, *options):
    return subprocess.check_output([exporter, *options, path, *names], text=True)


shipped = {(module, name): emit(root / f'{module}.rs', [name]) for module, name in items}
proof = marker.sub(lambda m: shipped[m.groups()].rstrip('\n'), template)
path = Path(destination)
path.write_text(proof)
original = ''.join(shipped[item] for item in items)
if emit(path, names, '--prusti') != original:
    raise SystemExit('source mismatch: DNS field windows')
if proof.count('k<=n-p') != 1:
    raise SystemExit('stale DNS source control')
wrong = path.with_suffix('.wrong.rs')
wrong.write_text(proof.replace('k<=n-p', 'k<n-p'))
if emit(wrong, names, '--prusti') == original:
    raise SystemExit('source check accepted a changed name boundary')
wrong.unlink()
print('PASS DNS window functions match shipped text; changed name boundary refused')
