"""Attach independent scanner contracts and check the executable text."""
import re
import subprocess
import sys
from pathlib import Path

exporter, output, scope = sys.argv[1:]
files = {
    'formats': {'scan_literal': 'stdio/format_grammar', 'width_digit': 'stdio/wide_scan'},
    'scanf-spec': dict.fromkeys(('Source::accept', 'Source::digit', 'width_digit', 'Spec', 'Spec::parse'), 'stdio/wide_scan'),
    'scanf-set': dict.fromkeys(('Source::accept', 'Set', 'Set::parse'), 'stdio/wide_scan'),
    'exponent': dict.fromkeys(('digit', 'observed', 'exponent_digits'), 'strtod/lib'),
    'decimal-small': dict.fromkeys(('digit', 'observed', 'plain_end', 'small_decimal'), 'strtod/lib'),
    'regex-count': {
        'BADBR': 'regex/standalone', 'byte_at': 'regex/chars',
        'accum': 'regex/bounds', 'count': 'regex/parse',
    },
    'catalogue': dict.fromkeys(('room', 'word', 'records', 'bound', 'find', 'nul'), 'cat/standalone'),
    'tzif': dict.fromkeys(('capacity', 'r_guard', 'read_be'), 'timezone/tzif'),
    'tz-number': dict.fromkeys(('digit', 'TEXT', 'number'), 'timezone/standalone'),
    'fnmatch-special': dict.fromkeys(('observed', 'find_closing', 'special'), 'fnmatch/lib'),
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
    'Spec::parse': (
        r'(while let Some\(d\)=f.digit\(\)\s*\{)',
        'width <= i32::MAX as usize && d < 10',
        'old(f.at) <= f.at && f.at <= f.full.len() && f.full === old(f.full)',
        'match position { Some(d) => d < 10, None => true }',
    ),
    'Set::parse': (
        r'(\bloop\s*\{)',
        'f.full === old(f.full) && f.at <= f.full.len() && search(f.full, old(f.at)) <= f.at',
        'match &set { Set::Listed(s, invert) => s.full === f.full && s.at == members(f.full, old(f.at)) && *invert == (word(f.full, old(f.at)) == 94), _ => false }',
        'forall(|j: usize| search(f.full, old(f.at)) <= j && j < f.at && j < f.full.len() ==> f.full[j] != 93 && f.full[j] != 0)',
    ),
    'exponent_digits': (
        r'(while p<s.len\(\)\s*\{)',
        'start <= p && p < s.len()',
        'forall(|q: usize| start <= q && q < p && q < s.len() ==> b\'0\' <= s[q] && s[q] <= b\'9\')',
        '0 <= v && v <= CAP && v == magnitude(s, start, p)',
    ),
    'small_decimal': (
        r'(while i<s.len\(\) && i-start<8\s*\{)',
        'start <= i && i < s.len() && i - start < 8',
        "forall(|q: usize| start <= q && q < i && q < s.len() ==> b'0' <= s[q] && s[q] <= b'9')",
        'value <= MAX_SMALL && value as i64 == magnitude(s, start, i)',
    ),
    'count': (
        r"(while let digit @ b'0'\.\.=b'9' = byte_at\(text, at\)\s*\{)",
        'old(at) <= at && at < text.len()',
        "forall(|q: usize| old(at) <= q && q < at && q < text.len() ==> b'0' <= text[q] && text[q] <= b'9')",
        'match n { None => at == old(at), Some(v) => old(at) < at && v < 256 && v == repeat_value(text, old(at), at) }',
    ),
    'find': (
        r'(while lo<hi\s*\{)',
        'lo < hi && hi <= count && start as u128 + count as u128 * 12 <= b.len() as u128',
    ),
    'nul': (
        r'(while i<b.len\(\)\s*\{)',
        'start <= i && i < b.len()',
        'forall(|j: usize| start <= j && j < i && j < b.len() ==> b[j] != 0)',
    ),
    'number': (
        r'(while j<s.len\(\) && digit\(s\[j\]\)\s*\{)',
        'i <= j && j < s.len()',
        "b'0' <= s[j] && s[j] <= b'9'",
        "forall(|k: usize| i <= k && k < j && k < s.len() ==> b'0' <= s[k] && s[k] <= b'9')",
        'n == residue(s, i, j)',
    ),
    'read_be': (
        r'(while i<word.len\(\)\s*\{)',
        'i < word.len() && word.len() == n',
        'forall(|j: usize| j < word.len() && j < n ==> word[j] == b[offset+j])',
        'acc as u128 == network_word(b, offset, i)',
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
if '// include decimal digit and slice contracts' in template:
    template = template.replace('// include decimal digit and slice contracts', Path(__file__).with_name('decimal-digits.rs.in').read_text())
if '// model slice.get(usize)' in template:
    template = template.replace('// model slice.get(usize)', Path(__file__).with_name('slice-get.rs.in').read_text())
if '// model Option::copied' in template:
    template = template.replace('// model Option::copied', Path(__file__).with_name('option-copied.rs.in').read_text())
if '// model slice.get(range)' in template:
    template = template.replace('// model slice.get(range)', Path(__file__).with_name('slice-range.rs.in').read_text())
if '// include fnmatch closer' in template:
    template = template.replace('// include fnmatch closer', Path(__file__).with_name('fnmatch-close.rs.in').read_text())
if '// include scanf cursor model' in template:
    template = template.replace('// include scanf cursor model', Path(__file__).with_name('scanf-cursor.rs.in').read_text())
if '// include scanf width' in template:
    template = template.replace('// include scanf width', Path(__file__).with_name('scanf-width.attrs').read_text().rstrip('\n'))
if scope == 'regex-count':
    template = template.replace('// repeat-digit contract', Path(__file__).with_name('regex-digit.attrs').read_text())
proof = re.sub(r'^[ \t]*// shipped (\w+(?:::\w+)?)$', checked_item, template, flags=re.M)
path = Path(output)
path.write_text(proof)
expected = ''.join(original.values())
if emit(path, files, '--prusti') != expected:
    raise SystemExit(f'source mismatch: {scope}')
mutant = path.with_suffix('.wrong.rs')
old, new = {
    'formats': ('i+=1;', 'i+=2;'),
    'scanf-spec': ('width=width_digit(width,d);', 'width=0;'),
    'scanf-set': ('if c==93 {return Some(set);}', 'if c==94 {return Some(set);}'),
    'readers': ('j+=1;', 'j+=2;'),
    'fnmatch-special': ('Some((kind, j))', "Some((b'=', j))"),
    'exponent': ('p+=1;', 'p+=2;'),
    'decimal-small': ('i-start<8', 'i-start<9'),
    'regex-count': ('at += 1;', 'at += 2;'),
    'catalogue': ('i+=1;', 'i+=2;'),
    'tzif': ('acc=acc*256', 'acc=acc*255'),
    'tz-number': ('j+=1;', 'j+=2;'),
}[scope]
if proof.count(old) != 1:
    raise SystemExit(f'stale {scope} source control')
mutant.write_text(proof.replace(old, new))
if emit(mutant, files, '--prusti') == expected:
    raise SystemExit(f'source comparison accepted a changed {scope} loop step')
mutant.unlink()
print(f'PASS {scope} match shipped Rust; changed loop step refused')
