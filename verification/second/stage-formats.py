"""Attach independent scanner contracts and check the executable text."""
import re
import subprocess
import sys
from pathlib import Path

exporter, output, scope = sys.argv[1:]
files = {
    'formats': {'scan_literal': 'stdio/format_grammar', 'width_digit': 'stdio/wide_scan'},
    'exponent': dict.fromkeys(('digit', 'observed', 'exponent_digits'), 'strtod/lib'),
    'regex-count': {
        'BADBR': 'regex/standalone', 'byte_at': 'regex/chars',
        'accum': 'regex/bounds', 'count': 'regex/parse',
    },
    'readers': {
        'observed': 'fnmatch/lib', 'find_closing': 'fnmatch/lib',
        'peek': 'timezone/standalone', 'skip': 'timezone/standalone',
        'event_kind': 'timezone/tzif', 'Layout': 'timezone/tzif',
        'header_size': 'cat/standalone', 'records': 'cat/standalone',
    },
}[scope]

# Each annotation is added inside the one loop in its shipped item.
loops = {
    'scan_literal': (
        r'(\bloop\s*\{)',
        'i < text.0.len()',
        "forall(|k: usize| k < i ==> text.0[k] != b'%' && text.0[k] != 0)",
    ),
    'exponent_digits': (
        r'(while p<s.len\(\)\s*\{)',
        'start <= p && p < s.len()',
        'forall(|q: usize| start <= q && q < p && q < s.len() ==> b\'0\' <= s[q] && s[q] <= b\'9\')',
        '0 <= v && v <= CAP && v == magnitude(s, start, p)',
    ),
    'count': (
        r"(while let digit @ b'0'\.\.=b'9' = byte_at\(text, at\)\s*\{)",
        'old(at) <= at && at < text.len()',
        "forall(|q: usize| old(at) <= q && q < at && q < text.len() ==> b'0' <= text[q] && text[q] <= b'9')",
        'match n { None => at == old(at), Some(v) => old(at) < at && v < 256 && v == repeat_value(text, old(at), at) }',
    ),
    'find_closing': (
        r'(while j<n && n-j>=2\s*\{)',
        'start <= j && j < n && n == p.len() && n-j >= 2',
        'forall(|q: usize| start <= q && q < j && q < n && n-q >= 2 ==> !(p[q] == k && p[q+1] == 93))',
    ),
}


def emit(path, names, *options):
    return subprocess.check_output([exporter, *options, path, *names], text=True)


original = {}
for name, file in files.items():
    crate, src = file.split('/')
    original[name] = emit(f'../../crates/velc-{crate}/src/{src}.rs', [name])


def checked_item(marker):
    name = marker[1]
    item = original[name].rstrip('\n')
    if name in loops:
        anchor, *invariants = loops[name]
        if len(re.findall(anchor, item)) != 1:
            raise SystemExit(f'{name} loop anchor changed')
        annotations = ''.join(f'prusti_contracts::body_invariant!({i});' for i in invariants)
        item = re.sub(anchor, lambda m: m[1] + annotations, item)
    return item


template = Path(__file__).with_name(f'{scope}.rs.in').read_text()
if scope in ('exponent', 'regex-count'):
    template = template.replace('// model slice.get(usize)', Path(__file__).with_name('slice-get.rs.in').read_text())
if scope == 'regex-count':
    template = template.replace('// repeat-digit contract', Path(__file__).with_name('regex-digit.attrs').read_text())
proof = re.sub(r'^// shipped (\w+)$', checked_item, template, flags=re.M)
path = Path(output)
path.write_text(proof)
expected = ''.join(original.values())
if emit(path, files, '--prusti') != expected:
    raise SystemExit(f'source mismatch: {scope}')
mutant = path.with_suffix('.wrong.rs')
old, new = {
    'formats': ('i+=1;', 'i+=2;'),
    'readers': ('j+=1;', 'j+=2;'),
    'exponent': ('p+=1;', 'p+=2;'),
    'regex-count': ('at += 1;', 'at += 2;'),
}[scope]
if proof.count(old) != 1:
    raise SystemExit(f'stale {scope} source control')
mutant.write_text(proof.replace(old, new))
if emit(mutant, files, '--prusti') == expected:
    raise SystemExit(f'source comparison accepted a changed {scope} loop step')
mutant.unlink()
print(f'PASS {scope} match shipped Rust; changed loop step refused')
