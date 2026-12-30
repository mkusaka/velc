import os, subprocess as sp, sys
from pathlib import Path
d=Path(sys.argv[1]); src=Path('crates/velc-strtod/src'); n=src/'numeral.rs'; f=src/'floatscan_aarch64.rs'
orig=n.read_text(); floats=f.read_text()
start=orig.index('fn decimal<'); end=orig.index('/// The value of a hexadecimal digit.',start)
old=orig[start:end]
key='''            } else if d!=0 {
                more=true;
            }'''
assert old.count(key)==1
tail='''            } else {
                more=more || d!=0;
                if gotrad {c=f.get();break;}
            }'''
sticky='''            } else if d!=0 {
                more=true;
                if gotrad {c=f.get();break;}
            }'''
stop='''        c=f.get();
    }
    if count!=0 {gotdig=true;}'''
assert old.count(stop)==1
def skip(mode):
    if mode=='split':
        inner=old.replace(stop,'''        c=f.get();
        if used==2*WORD_DIGITS && gotrad {break;}
    }
    while dec(c).is_some()
        invariant f.after(c),f.source.len()==old(f).source.len()
        decreases f.source.len()+1-f.pos
    {
        more=more || c!=48;
        count=count.wrapping_add(1);
'''+stop)
    else:
        extra='' if mode=='sticky' else '        more=more || c!=48;\n'
        inner=old.replace(key,sticky if mode=='sticky' else tail).replace(stop,'''        c=f.get();
    }
    while dec(c).is_some()
        invariant f.after(c),f.source.len()==old(f).source.len()
        decreases f.source.len()+1-f.pos
    {
'''+extra+'''        count=count.wrapping_add(1);
'''+stop)
    return orig[:start]+inner+orig[end:]
for label in ['repeat','plain','split','sticky','tail','split-plain','sticky-plain','tail-plain','split-exp']:
    mode=label.split('-')[0]; text=orig if mode in ('repeat','plain') else skip(mode)
    if label.endswith('exp'):text=text.replace('#[inline(always)]\nfn exponent<','#[inline(never)]\nfn exponent<')
    n.write_text(text);f.write_text(floats.replace('#[cold]\nfn hexfloat','fn hexfloat') if label.endswith('plain') else floats)
    print('VARIANT',label,flush=True)
    sp.run(['python3','tools/aarch64/build.py','--out',d/'objs','--verus',os.environ['VERUS'],'strtod'],check=True)
    sp.run(['size',d/'objs/strtod.o'],check=True)
    sp.run(['python3','tools/aarch64/sdk.py','--objects',d/'objs','--prefix',d/'sdk'],check=True)
    sp.run(['python3','pair.py'],cwd=d,env={**os.environ,'SDK':str(d/'sdk'),'TRIAL':label},check=True)
