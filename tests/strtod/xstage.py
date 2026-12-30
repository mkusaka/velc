import os,subprocess as sp,sys,itertools,re
from pathlib import Path as P
root=P.cwd();d=P(sys.argv[1]);sdk=d/'current';ver=os.environ['VERUS_DIR']
src=root/'crates/velc-strtod/src';original={p:p.read_text() for p in src.glob('*.rs')}
members=sp.check_output(['ar','t',sdk/'libvelc-units.a'],text=True).splitlines();assert all((sdk/m).exists() for m in members)
def trial(opts):
 for p,s in original.items():
    if p.name=='scaled.rs' and 'early' in opts:
        s=s.replace('    let bits = to.bits - (least - exponent).max(0);','''    if cfg!(target_arch = "x86_64") && exponent < least {
        return None;
    }
    let bits = to.bits - (least - exponent).max(0);''')
    if p.name=='decimal_workspace.rs':
        if 'bracket' in opts:
            i=s.index('        if let Some(approx) = self.estimate(src)');j=s.index('\n    }\n}',i)
            s=s[:i]+'''        let (mut lo, mut hi) = (0, 1u128 << 72);
        if let Some(approx) = self.estimate(src) {
            let lower = approx.saturating_sub(1 << 21);
            let upper = approx.saturating_add(1 << 21);
            if upper < hi && self.cmp(src, lower, plus) >= 0 && self.cmp(src, upper, plus) < 0 {
                (lo, hi) = (lower, upper);
            }
        }
        while hi - lo > 1 {
            let q = midpoint(lo, hi);
            if self.cmp(src, q, plus) >= 0 {
                lo = q;
            } else {
                hi = q;
            }
        }
        lo'''+s[j:]
        if 'tight' in opts:
            s=s.replace('1 << 21','1 << 17')
        if 'nineteen' in opts:
            s=s.replace('if seen == 17','if seen == 19')
        if 'pow' in opts or 'chunks' in opts:
            i=s.index('        if delta > 0 {');j=s.index('        Some(div_word(',i)
            change='''        if delta > 0 {
            a = a.checked_mul(10u128.pow(delta as u32))?;
        } else {
            b = b.checked_mul(10u64.pow((-delta) as u32))?;
        }
'''
            if 'chunks' in opts:
                change='''        if delta > 0 {
            for _ in 0..delta / 9 {
                a = a.checked_mul(BASE)?;
            }
            a = a.checked_mul(u128::from(*P10.get((delta % 9) as usize)?))?;
        } else {
            for _ in 0..-delta / 9 {
                b = b.checked_mul(BASE as u64)?;
            }
            b = b.checked_mul(*P10.get((-delta % 9) as usize)?)?;
        }
'''
            s=s[:i]+change+s[j:]
        if 'div' in opts:
            s=s.replace('ycarry = t / BASE;\n                b = (t % BASE) as u64 * teny + ys;', '''ycarry = div_word(t, const { core::num::NonZeroU64::new(BASE as u64).unwrap() });
                b = (t - ycarry * BASE) as u64 * teny + ys;''')
    if p.name=='lib.rs' and ('outline' in opts or 'borrow' in opts):
        i=s.index('fn numeric(mut a: Num');j=s.index('    let dpos = a.scale',i);k=s.index('fn conversion(',j)
        part=s[i:j];rest=s[j:k]
        if 'outline' in opts:
            part=part.replace('fn numeric(mut a: Num','fn numeric(a: Num')
            part+='''    wide_numeric(a, f, mode, narrow)
}
#[inline(never)]
fn wide_numeric(mut a: Num, f: F, mode: u32, narrow: bool) -> (u64, i32, i32) {
    let sign = f.sign(a.negative);
    let min_sub = (f.emin - f.frac as i32) as i64;
'''
            if 'chill' in opts:part=part.replace('#[inline(never)]\nfn wide_numeric','#[cold]\n#[inline(never)]\nfn wide_numeric')
        if 'borrow' in opts:
            part=part.replace('mut a: Num','a: &mut Num').replace('fn numeric(a: Num','fn numeric(a: &mut Num')
            rest=rest.replace('&a,','a,').replace('whole_and_short(&a)','whole_and_short(a)')
            s=s[:k]+s[k:].replace('Parsed::Num(a) => {','Parsed::Num(ref mut a) => {')
        s=s[:i]+part+rest+s[k:]
    if 'first' in opts and p.name=='lib.rs':
        s=s.replace('if n.n == 1 {\n                            n.n = append_words(&mut n.d, 1,','if n.n <= 1 {\n                            n.n = append_words(&mut n.d, n.n,')
    if 'share' in opts:
        if p.name=='lib.rs':
            i=s.index('fn parse<const N:');j=s.index('    let mut p = 0;',i);k=s.index('#[derive(Clone, Copy)]',j)
            old=s[j:k];new=old.replace('DEC_LIMIT','limit').replace('BUILD_DECIMAL','build_decimal').replace('N == 16 || N == 24','N == 16 || !build_decimal').replace('N >= 16 && limit == 100','N == 16 && limit == 100')
            if 'flag' in opts:new='    let build_decimal = limit <= DEC;\n'+new
            sig='#[inline(never)]\nfn parse<const N: usize>(s: &(impl Units + ?Sized),strict:bool,limit:usize'+('' if 'flag' in opts else ',build_decimal:bool')+')->Parsed<N>{\n'
            s=s[:i]+sig+new+s[k:]
        s=re.sub(r'parse::<(16|24|LIMBS), (\w+), (true|false)>\(bytes, strict\)', lambda m:'parse::<'+('{super::LIMBS}' if m[1]=='24' else m[1])+'>(bytes,strict,'+m[2]+('' if 'flag' in opts else ','+m[3])+')',s).replace('a: Num<24>', 'a: Num')
    if 'head' in opts and p.name=='lib.rs':
        i=s.index('fn parse<const N:');j=s.index('    let mut p = 0;',i);k=s.index('    let hex =',j)
        old=s[j:k];new=re.sub(r'return Parsed::(.*);',r'return Err(Lead::\1);',old)
        s=s[:i]+'''enum Lead {Invalid(i32), Inf(bool,usize), Nan(usize)}
#[inline(never)]
fn lead(s:&(impl Units+?Sized),strict:bool)->Result<(usize,bool),Lead>{
'''+new+'''    Ok((p,negative))
}
'''+s[i:j]+'''    let (mut p, negative) = match lead(s,strict) {
        Ok(v)=>v, Err(Lead::Invalid(e))=>return Parsed::Invalid(e), Err(Lead::Inf(n,k))=>return Parsed::Inf(n,k), Err(Lead::Nan(k))=>return Parsed::Nan(k),
    };
'''+s[k:]
    if 'large' in opts and p.name=='lib.rs':
        i=s.index('fn compact_binary80_plan(');j=s.index('struct Big<',i);s=s[:i]+s[i:j].replace('[0u64;16]','[0u64;LIMBS]')+s[j:]
    for f in opts:
        if f in ('share','large','head','flag','outline','chill','borrow','first','pow','bracket','chunks','div','early','tight','nineteen'):continue
        cold=f.startswith('!');f=f.lstrip('!')
        pattern=r'(?m)^(    )?(?:#\[inline\(always\)\]\n(?:    )?)?((?:pub\(super\) )?(?:const )?fn '+f+r'[<(])'
        def apply(m):
            pad=m.group(1) or '';return pad+('#[cold]' if cold else '#[inline(never)]')+'\n'+pad+m.group(2)
        s=re.sub(pattern,apply,s)
    if s!=p.read_text():p.write_text(s)
 sp.run(['rustc','--crate-name','velc_strtod','--edition','2024','--crate-type','lib','-Copt-level=3','-Cpanic=abort','-Crelocation-model=pic','-Ccodegen-units=1','-Cmetadata=velc','--emit=obj','-Dwarnings','--extern','vstd='+ver+'/libvstd.rlib','-Ldependency='+ver,'crates/velc-strtod/src/standalone.rs','-o',sdk/'strtod.o'],check=True)
 sp.run(['python3','tools/split_unit.py',sdk/'libvelc.a',*[sdk/m for m in members]],check=True)
os.chdir(d);os.environ['BASE']=os.environ['SDK'];os.environ['SDK']=str(sdk)
ns={'__file__':str(d/'run.py')};exec(P('run.py').read_text().split('with tempfile.TemporaryDirectory()')[0],ns);ns['libs']=ns['libs'][:1]
P('main.c').write_text('int main(void){return 0;}\n')
def measure(opts):
    os.chdir(root);trial(opts);os.chdir(d);ns['link']('main.c',['sscanf']);run=ns['run']
    return int(run('size','v').splitlines()[1].split()[0]),int(run('size',sdk/'strtod.o').splitlines()[1].split()[0])
base=measure([]);print('base',base,flush=True)
cold=['!wide_result','radix_seed_cells','!one_cmp','!convert80_bounded']
chosen=['bracket','tight']
for group in [['baseline'],cold,chosen,chosen+['pow'],chosen+['pow','nineteen'],chosen+cold,chosen+['pow']+cold,chosen+['nineteen']+cold,chosen+['!estimate']+cold,chosen+['normal']+cold]:
    size=measure(group);print('trial',group,size,flush=True)
    sp.run(['python3','pair.py'],cwd=d,env={**os.environ,'TRIAL':'+'.join(group)},check=True)
