import os,subprocess as sp,sys,itertools,re
from pathlib import Path as P
root=P.cwd();d=P(sys.argv[1]);sdk=d/'current';ver=os.environ['VERUS_DIR']
src=root/'crates/velc-strtod/src';original={p:p.read_text() for p in src.glob('*.rs')}
members=sp.check_output(['ar','t',sdk/'libvelc-units.a'],text=True).splitlines();assert all((sdk/m).exists() for m in members)
def trial(opts):
 for p,s in original.items():
    for f in opts:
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
base=measure([]);print('base',base,flush=True);out=[];options=[]
for name in ['significant','power_of_two','whole_and_short','!whole_and_short','!wide_result','!exact_overflow','!decimal_bounded','!one_cmp','!quotient','!convert80_bounded','!far','!deeper_dec80_image','!near_min_dec80_image','!floor_dec80_image','compact_dec_image','radix_seed_cells','compact_scale_numerator','compact_pow5','compact_shortcut','reference80_cells','divide_small_words','ratio_floor_words','halve_words','quotient_loop','normal','high_half','wide','parts','append_words']:
    size=measure([name]);delta=size[0]-base[0];out.append(f'{name}: {delta} {size[1]-base[1]}');print(out[-1],flush=True)
    if delta< -70:options.append((delta,name))
print('::notice title=deltas::'+'%0A'.join(out),flush=True)
keys=[]
for _,k in sorted(options):
    if k.lstrip('!') not in [v.lstrip('!') for v in keys]:keys.append(k)
sets=[keys[:2],keys[:4],keys[:6],keys,[k for k in keys if k.startswith('!')],[k for k in keys if not k.startswith('!')],['compact_dec_image','radix_seed_cells']]
for group in dict.fromkeys(tuple(g) for g in sets if g):
    size=measure(group);print('trial',group,size,flush=True)
    if size[0]<base[0]:sp.run(['python3','pair.py'],cwd=d,env={**os.environ,'TRIAL':'+'.join(group)},check=True)
