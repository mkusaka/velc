"""Stage the DNS header and endian helpers with their original module binding."""
import re
import subprocess
import sys
from pathlib import Path

exporter, destination, *extra = sys.argv[1:]
traversal = extra == ['traversal']
root = Path(__file__).resolve().parents[2] / 'crates/velc-net_unit/src'


def emit(path, names, *options):
    return subprocess.check_output([exporter, *options, path, *names], text=True)


def template(name):
    return Path(__file__).with_name(name).read_text()


def stage(input_template, source, output, expected):
    content = template(input_template)
    content = content.replace('// model slice.get(usize)', template('slice-get.rs.in'))
    content = content.replace('// include get16', template('dns-get16.rs.in'))
    if '// include record windows' in content:
        windows = template('dns-windows.rs.in').split('// shipped wire_names octets\n', 1)[1]
        content = content.replace('// include record windows', windows.replace('// shipped wire_records ', '// shipped '))
    marker = re.compile(r'^// shipped (\w+)$', re.M)
    names = marker.findall(content)
    if names != expected:
        raise SystemExit(f'{input_template}: expected DNS source markers {expected}, got {names}')
    proof = marker.sub(lambda m: emit(source, [m[1]]).rstrip('\n'), content)
    if input_template == 'dns-traversal.rs.in':
        loop = re.compile(r'(while i<count\s*\{)')
        if len(loop.findall(proof)) != 1:
            raise SystemExit('stale DNS traversal loop anchor')
        minimum = 'at as u128 >= start as u128 + i as u128 * (if question { 5 } else { 11 })'
        proof = loop.sub(lambda m: m[1] + ''.join(f'prusti_contracts::body_invariant!({inv});' for inv in (
            'i < count',
            'i == 0 ==> at == start',
            'i > 0 ==> at <= s.len()',
            minimum,
        )), proof)
    output.write_text(proof)
    original = emit(source, names)
    if emit(output, names, '--prusti') != original:
        raise SystemExit('source mismatch: DNS field readers')
    return proof, names, original


dst = Path(destination)
stage('dns-wire.rs.in', root / 'wire.rs', dst.with_name('wire.rs'), ['decode16', 'decode32'])
if traversal:
    file = dst.with_name('wire_names.rs')
    names = ['octets', 'skip']
    original = emit(root / 'wire_names.rs', names)
    anchor = '\npub (super) fn skip ('
    if original.count(anchor) != 1:
        raise SystemExit('stale DNS name theorem binding')
    # This contract is discharged by name_skip_fits over the same shipped
    # function and checked before using this proof crate.
    contract = '#[prusti_contracts::ensures(match result { Some(end) => start < end && end <= s.len(), None => true })]'
    annotated = '#[prusti_contracts::requires(p <= n)]\n' + original.replace(anchor, '\n' + contract + anchor)
    file.write_text(annotated)
    if emit(file, names, '--prusti') != original:
        raise SystemExit('source mismatch: DNS name theorem input')
    file.write_text(annotated.replace(contract, '#[prusti_contracts::trusted]\n' + contract))
    proof, names, original = stage(
        'dns-traversal.rs.in', root / 'wire_records.rs', dst,
        ['get16', 'advance', 'header_len', 'record_start', 'next_record', 'skip'],
    )
    control, mutant = 'if question {at=data;}', 'if question {at=name;}'
else:
    proof, names, original = stage(
        'dns-fields.rs.in', root / 'wire_records.rs', dst, ['get16', 'get32', 'Header', 'header'],
    )
    control, mutant = 'Header{id,flags,counts:[a,b,c,d]}', 'Header{id:flags,flags:id,counts:[a,b,c,d]}'
if proof.count(control) != 1:
    raise SystemExit('stale DNS source control')
wrong = dst.with_suffix('.wrong.rs')
wrong.write_text(proof.replace(control, mutant))
if emit(wrong, names, '--prusti') == original:
    raise SystemExit('source check accepted changed DNS reader')
wrong.unlink()
print('PASS DNS reader functions match shipped text; source control refused')
