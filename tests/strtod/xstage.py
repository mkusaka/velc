import os,subprocess as sp,sys
from pathlib import Path as P
root=P.cwd(); d=P(sys.argv[1]); sdk=d/'current'; ver=os.environ['VERUS_DIR']
src=root/'crates/velc-strtod/src'; original={p:p.read_text() for p in src.glob('*.rs')}
members=sp.check_output(['ar','t',sdk/'libvelc-units.a'],text=True).splitlines(); assert all((sdk/m).exists() for m in members)
def trial(name):
 print('VARIANT',name,flush=True)
 for p,s in original.items():
    if p.name=='decimal_workspace.rs' and 'origin' not in name:
        a=s.index('                self.err = self.err.saturating_add');b=s.index('                self.omitted',a)
        s=s[:a]+'''                // Insert the high carry and collect the discarded low cell in one pass.
                for word in self.digits.iter_mut().rev() {
                    core::mem::swap(word, &mut carry);
                }
                self.err = self.err.saturating_add(u128::from(carry) + BASE - 1) / BASE;
'''+s[b:]
        s=s.replace('    pub(super) fn cmp(', '    #[inline(never)]\n    pub(super) fn cmp(')
    for key,func in [('compare','compare_words'),('sub','subtract_and_trim'),('width','width_words'),('shift','shift_words')]:
        if key in name: s=s.replace('#[inline(never)]\nfn '+func+'<','#[inline(always)]\nfn '+func+'<')
    if p.name=='lib.rs' and 'lex' in name:
        for f in ['keyword','exp']:s=s.replace('fn '+f+'(s:', '#[inline(never)]\nfn '+f+'(s:')
    if p.name=='binary80.rs' and 'seed' in name:
        for f in ['compact_dec_image','radix_seed_cells','dec_shape']:s=s.replace('#[inline(always)]\nfn '+f+'(', '#[inline(never)]\nfn '+f+'(')
    if s!=p.read_text():p.write_text(s)
 if name!='origin':
    sp.run(['rustc','--crate-name','velc_strtod','--edition','2024','--crate-type','lib','-Copt-level=3','-Cpanic=abort','-Crelocation-model=pic','-Ccodegen-units=1','-Cmetadata=velc','--emit=obj','-Dwarnings','--extern','vstd='+ver+'/libvstd.rlib','-Ldependency='+ver,'crates/velc-strtod/src/standalone.rs','-o',sdk/'strtod.o'],check=True)
    sp.run(['python3','tools/split_unit.py',sdk/'libvelc.a',*[sdk/m for m in members]],check=True)
 sp.run(['size',sdk/'strtod.o'],check=True)
 sp.run(['python3','pair.py'],cwd=d,env={**os.environ,'BASE':os.environ['SDK'],'SDK':str(sdk),'TRIAL':name},check=True)
for n in ['origin','move','compare','sub','compare-sub','compare-sub-width','compare-sub-lex','compare-sub-seed','compare-sub-lex-seed']:
 trial(n)
