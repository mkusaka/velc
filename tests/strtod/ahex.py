import os, subprocess as sp, sys
from pathlib import Path
d=Path(sys.argv[1]); src=Path('crates/velc-strtod/src'); f=src/'floatscan_aarch64.rs'
floats=f.read_text(); i=floats.index('    // The digits after the first eight'); j=floats.index('    while x < 0x8000_0000',i)
common='''    let tail = (number.next << 1) | u128::from(number.more);
    let bits_after = 4 * number.used as i32 + 1;
'''
chunks='''    let hi = Q::from_u64((tail >> 64) as u64);
    let lo = Q::from_u64(tail as u64);
    let mut y = (hi * Q::pow2(64) + lo) * Q::pow2(-bits_after);
'''
short='''    let mut y = Q::from_u64(tail as u64);
    if tail >> 64 != 0 {
        y = y + Q::from_u64((tail >> 64) as u64) * Q::pow2(64);
    }
    y = y * Q::pow2(-bits_after);
'''
packed='''    let mut y = if tail == 0 {
        Q::ZERO
    } else {
        let top = 127 - tail.leading_zeros();
        let scale = Q::pow2(top as i32 - bits_after - 1);
        Q(scale.0 + (tail << (112 - top)))
    };
'''
variants={'chunks':chunks,'short':short,'packed':packed}
for label in ['chunks','short','packed','chunks-plain','short-plain','packed-plain']:
    name=label.split('-')[0]; s=floats[:i]+common+variants[name]+floats[j:]
    if label.endswith('plain'):s=s.replace('#[cold]\nfn hexfloat','fn hexfloat')
    f.write_text(s)
    print('VARIANT',label,flush=True)
    sp.run(['python3','tools/aarch64/build.py','--out',d/'objs','--verus',os.environ['VERUS'],'strtod'],check=True)
    sp.run(['size',d/'objs/strtod.o'],check=True)
    sp.run(['python3','tools/aarch64/sdk.py','--objects',d/'objs','--prefix',d/'sdk'],check=True)
    sp.run(['python3','pair.py'],cwd=d,env={**os.environ,'SDK':str(d/'sdk'),'TRIAL':label},check=True)
