import os, subprocess as sp, sys
from pathlib import Path
d = Path(sys.argv[1]); p=Path('crates/velc-strtod/src/scaled.rs'); orig=p.read_text()
def run(*args, **kw):sp.run(args,check=True,**kw)
start=orig.index('        #[cfg(target_arch = "aarch64")]\n        let factor = match FACTORS.0')
end=orig.index('    }\n    // The value is',start)
product='''        #[cfg(target_arch = "aarch64")]
        if let Some(factor) = FACTORS.0.get((j + 7) as usize) {
            (low, high, sticky) = high_half(product, &factor.m);
            scale += 256 - factor.shift;
        } else {
            let (lo, hi, tail, shift) = outer_product(product, (j - LOW) as usize)?;
            (low, high, sticky) = (lo, hi, tail);
            scale += 256 - shift;
        }
'''
extra='''
#[cfg(target_arch = "aarch64")]
#[inline(never)]
fn outer_product(product: (u128,u128), i:usize) -> Option<(u128,u128,bool,i32)> {
    let factor = outer_factor(i)?;
    let (low, high, sticky) = high_half(product, &factor.m);
    Some((low,high,sticky,factor.shift))
}
'''
prod=(orig[:start]+product+orig[end:]+extra).replace('#[inline(never)]\nfn outer_factor','# [inline(always)]\nfn outer_factor')
cold=lambda s:s.replace('#[inline(never)]\nfn outer_', '#[cold]\n#[inline(never)]\nfn outer_')
outline=lambda s:s.replace('#[inline(always)]\nconst fn high_half', '#[inline(never)]\nconst fn high_half')
part=lambda s:s.replace('#[inline(always)]\nfn parts(', '#[inline(never)]\nfn parts(')
scaled=lambda s:s.replace('#[inline(always)]\npub(super) fn scaled(', '#[inline(never)]\npub(super) fn scaled(')
fast=lambda s:s.replace('let factor = match FACTORS.0.get((j + 7) as usize) {','let factor = if j == -1 {&FACTORS.0[6]}else{match FACTORS.0.get((j + 7) as usize) {').replace('None => &outer_factor((j - LOW) as usize)?,\n        };','None => &outer_factor((j - LOW) as usize)?,\n        }};')
def norm(s):
 s=s.replace('static FINE: [u128; STEP as usize] = {','static FINE: ([u128; STEP as usize], [u8; STEP as usize]) = {\n    let mut shifts = [0; STEP as usize];').replace('table[i] = p;', 'shifts[i] = p.leading_zeros() as u8;\n        table[i] = p << shifts[i];').replace('    table\n};','    (table, shifts)\n};',1)
 s=s.replace('let fine = *FINE.get(q.rem_euclid(STEP) as usize)?;', 'let index = q.rem_euclid(STEP) as usize;\n    let fine = *FINE.0.get(index)?;').replace('let up = fine.leading_zeros();','let up = u32::from(*FINE.1.get(index)?);').replace('fine << (up & 127)', 'fine')
 return s.replace('let Some(fine) = FINE.get(q as usize) else {','let Some(fine) = FINE.0.get(q as usize) else {').replace('wide(odd(x), *fine)', 'wide(odd(x), odd(*fine))')
variants={'units-hex':norm(cold(orig)),'units-hex-direct':norm(orig),'units-hex-fast':norm(fast(cold(orig))),'units-hex-prod':norm(cold(prod)),'units-hex-parts':part(norm(cold(orig))),'units-hex-share':outline(norm(cold(orig))),'units-hex-plain':cold(orig),'units-hex-simple':norm(cold(orig)),'units-hex-simple-prod':norm(cold(prod))}
numeral=p.with_name('numeral.rs');ns=numeral.read_text();floatscan=p.with_name('floatscan_aarch64.rs');fs=floatscan.read_text()
for name,source in variants.items():
 print('VARIANT',name,flush=True);p.write_text(source)
 numeral.write_text(ns.replace('#[inline(always)]\npub(super) fn read<','#[inline(never)]\npub(super) fn read<') if name=='read' else ns)
 code=fs.replace('fn hexfloat(', '#[cold]\nfn hexfloat(') if 'hex' in name else fs
 if 'units' in name:
    code=code.replace('let mut unit = 1u64;\n        for _ in WORD_DIGITS..used {\n            unit *= 10;\n        }','let unit = if used == 2 * WORD_DIGITS { 10_000_000_000_000_000_000u64 } else { 10u64.pow(used - WORD_DIGITS) };')
    code=code.replace('10_000_000_000_000_000_000u64', '10u64.pow(WORD_DIGITS)')
    if 'simple' in name:code=code.replace('if used == 2 * WORD_DIGITS { 10u64.pow(WORD_DIGITS) } else { 10u64.pow(used - WORD_DIGITS) }', '10u64.pow(used - WORD_DIGITS)')
    assert 'let mut unit' not in code
 floatscan.write_text(code)
 run('python3','tools/aarch64/build.py','--out',d/'objs','--verus',os.environ['VERUS'],'strtod')
 run('size',d/'objs/strtod.o')
 run('python3','tools/aarch64/sdk.py','--objects',d/'objs','--prefix',d/'sdk')
 run('python3','pair.py',cwd=d,env={**os.environ,'BASE':os.environ['SDK']+'/lib','SDK':str(d/'sdk'),'TRIAL':name})
