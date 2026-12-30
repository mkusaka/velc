import os,subprocess as sp,sys
from pathlib import Path as P
root=P.cwd(); d=P(sys.argv[1]); sdk=d/'current'; ver=os.environ['VERUS_DIR']
src=root/'crates/velc-strtod/src'; original={p:p.read_text() for p in src.glob('*.rs')}
members=sp.check_output(['ar','t',sdk/'libvelc-units.a'],text=True).splitlines(); assert all((sdk/m).exists() for m in members)
def trial(name):
 print('VARIANT',name,flush=True)
 for p,s in original.items():
    if p.name=='decimal_workspace.rs':
        if 'cell' in name:
            a=s.index('                for _ in 0..9 {');b=s.index('                a += xcarry;',a)
            s=s[:a]+'''                while ptr != 0 && radix < BASE as u64 {
                    ptr -= 1;
                    let byte = s.get_byte(ptr);
                    if byte != b'.' {
                        a += u64::from(byte - b'0') * radix;
                        radix *= 10;
                    }
                }
'''+s[b:]
        if 'chunk' in name:
            a=s.index('        if delta > 0 {');b=s.index('        Some(div_word',a)
            s=s[:a]+'''        let n = delta.unsigned_abs() as usize;
        let tail = *P10.get(n % 9)?;
        if delta > 0 {
            for _ in 0..n / 9 {
                a = a.checked_mul(BASE)?;
            }
            a = a.checked_mul(u128::from(tail))?;
        } else {
            for _ in 0..n / 9 {
                b = b.checked_mul(BASE as u64)?;
            }
            b = b.checked_mul(tail)?;
        }
'''+s[b:]
        if 'hint' in name:s=s.replace('    fn estimate(', '    #[inline(never)]\n    fn estimate(')
    if p.name=='lib.rs':
        if 'one' in name:
            k='    let ghost original=words@;\n    let mut carry=digit;';assert s.count(k)==1
            s=s.replace(k,'''    let ghost original=words@;
    if used==1 && N>0 {
        let x=words[0];
        let (low,high)=append_split(limb(x,base,digit));
        if high==0 {
            words[0]=low;
            proof {
                let empty=Seq::<u64>::empty();
                assert(original.take(1)=~=seq![x]+empty);
                assert(words@.take(1)=~=seq![low]+empty);
                prepend_word(empty,x);
                prepend_word(empty,low);
            }
            return (1,0);
        }
    }
    let mut carry=digit;''')
        if 'prefix' in name:
            a=s.index('fn keyword(s:');b=s.index('fn exp(s:',a);s=s[:a]+s[b:]
            s=s.replace('if keyword(s, p, b"nan") {','if s.match_prefix(p, b"nan") == 3 {').replace('fn prefix(s:&[u8],','#[inline(never)]\nfn prefix(s:&[u8],')
        if 'first' in name:
            s=s.replace('let inf = s.match_prefix(p, b"infinity");','let letter = lc(at(s, p));\n    let inf = if letter == b\'i\' {s.match_prefix(p, b"infinity")} else {0};').replace('if s.match_prefix(p, b"nan") == 3 {','if letter == b\'n\' && s.match_prefix(p, b"nan") == 3 {')
        if 'exp' in name:
            s=s.replace('fn exp(s:', '#[inline(never)]\nfn exp(s:').replace('#[inline(always)]\nfn compact_exp_digits(', '#[inline(never)]\nfn compact_exp_digits(')
        if 'half' in name:s=s.replace('#[inline(always)]\nfn halve_words<','#[inline(never)]\nfn halve_words<')
    if p.name=='binary80.rs' and 'seed' in name:
        for f in ['compact_dec_image','radix_seed_cells']:s=s.replace('#[inline(always)]\nfn '+f+'(', '#[inline(never)]\nfn '+f+'(')
    if s!=p.read_text():p.write_text(s)
 sp.run(['rustc','--crate-name','velc_strtod','--edition','2024','--crate-type','lib','-Copt-level=3','-Cpanic=abort','-Crelocation-model=pic','-Ccodegen-units=1','-Cmetadata=velc','--emit=obj','-Dwarnings','--extern','vstd='+ver+'/libvstd.rlib','-Ldependency='+ver,'crates/velc-strtod/src/standalone.rs','-o',sdk/'strtod.o'],check=True)
 sp.run(['python3','tools/split_unit.py',sdk/'libvelc.a',*[sdk/m for m in members]],check=True)
 sp.run(['size',sdk/'strtod.o'],check=True)
 sp.run(['python3','pair.py'],cwd=d,env={**os.environ,'BASE':os.environ['SDK'],'SDK':str(sdk),'TRIAL':name},check=True)
for n in ['one','one-cell','one-cell-exp','one-cell-prefix','one-cell-prefix-first','one-cell-prefix-exp','one-cell-prefix-first-exp','one-cell-prefix-exp-seed','one-cell-prefix-first-exp-seed']:
 trial(n)
