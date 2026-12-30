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
variants={'scaled':scaled(orig),'scaled-cold':scaled(cold(orig)),'scaled-prod':scaled(cold(prod)),'fast':fast(orig),'fast-cold':fast(cold(orig)),'fast-parts':part(fast(orig)),'read':cold(prod),'float':cold(prod),'hex':cold(prod)}
numeral=p.with_name('numeral.rs');ns=numeral.read_text();floatscan=p.with_name('floatscan_aarch64.rs');fs=floatscan.read_text()
for name,source in variants.items():
 print('VARIANT',name,flush=True);p.write_text(source)
 numeral.write_text(ns.replace('#[inline(always)]\npub(super) fn read<','#[inline(never)]\npub(super) fn read<') if name=='read' else ns)
 floatscan.write_text(fs.replace('fn floatscan<','#[inline(never)]\nfn floatscan<') if name=='float' else fs.replace('fn hexfloat(', '#[cold]\nfn hexfloat(') if name=='hex' else fs)
 run('python3','tools/aarch64/build.py','--out',d/'objs','--verus',os.environ['VERUS'],'strtod')
 run('size',d/'objs/strtod.o')
 run('python3','tools/aarch64/sdk.py','--objects',d/'objs','--prefix',d/'sdk')
 run('python3','pair.py',cwd=d,env={**os.environ,'BASE':os.environ['SDK']+'/lib','SDK':str(d/'sdk'),'TRIAL':name})
