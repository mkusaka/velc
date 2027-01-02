from pathlib import Path
import os, statistics, hashlib, shutil
s=Path('run.py').read_text().split('with tempfile.TemporaryDirectory()')[0]
prior=os.environ.get('PRIOR')
s=s.replace("'-o', exe,", "'-Wl,-Map='+exe+'.map', '-o', exe,")
assert "'-Wl,--build-id=none'" in s
s = s.replace("'-Wl,--build-id=none'", "'-Wl,--build-id=none,--sort-section=name,--section-start=.text=0x402020'")
exec(s.replace("('v', 'm')", "('v', 'm', 'b', 'p')"))
libs.append(Path(os.environ['BASE']))
if prior:libs.append(Path(prior))
os.environ.update(TZ='UTC0',LC_ALL='C')
os.sched_setaffinity(0,{max(os.sched_getaffinity(0))})
print('TARGET',os.uname().machine,os.sched_getaffinity(0),flush=True)
summary=[]
Path('main.c').write_text('int main(void){return 0;}\n')
for name in ('fscanf','sscanf','strtod','strtold'):
    link('main.c',[name])
    if prior and name=='strtod':
        def text(exe):
            run('objcopy','-O','binary','--only-section=.text',exe,exe+'.text')
            data=Path(exe+'.text').read_bytes();assert data
            return data
        a,b=text('v'),text('p');diff=[i for i,(x,y) in enumerate(zip(a,b)) if x!=y]
        print('TEXTDIFF',name,len(a),len(b),len(diff),diff[:12],flush=True)
    for x in ('bvmp' if prior else 'bvm'):
        run('./'+x)
        print('SIZE',name,x,*run('size',x).splitlines()[1].split()[:3],hashlib.sha256(Path(x).read_bytes()).hexdigest()[:16],symbols(x),flush=True)
        summary.append(' '.join(['SIZE',name,x,*run('size',x).splitlines()[1].split()[:3],hashlib.sha256(Path(x).read_bytes()).hexdigest()[:16]]))
        assert not any(t in run('nm','-C',x) for t in ('panic','::fmt::','printf'))
        if x in 'vmp' and name in ('fscanf','sscanf'):
            print('PARTS', name, x, ' '.join('='.join(row.split()[:2]) for row in run('size','-A',x).splitlines()
                  if row.split() and row.split()[0] in ('.text','.rodata','.eh_frame','.eh_frame_hdr')),flush=True)
            print('LARGEST',name,x,'; '.join(reversed(run('nm','-SC','--size-sort',x).splitlines()[-22:])),flush=True)
            if x in 'vp':
                data=run('nm','-SC','--size-sort',x).splitlines()
                for row in data:
                    if any(key in row for key in ('velc_strtod::float_parse','__velc_scan_limbs','__velc_hex80_stage','velc_strtod::limbs')):
                        print('FP-SYMBOL',name,x,row,flush=True)
            for row in Path(x+'.map').read_text().split('Discarded input sections',1)[0].splitlines():
                if any(word in row for word in ('vfscanf','vsscanf','floatscan','decfloat','intscan','strtod','scan_float','scan_limbs')):
                    print('PULL', name, x, row.strip(),flush=True)
bench=Path('bench.c').read_text()
code=bench[:bench.index('static int midnight')]+r'''
int main(int argc,char **argv) {
    int timed=argc>1, r=0, i32=0; long i64=0; double d=0; char *end=NULL; const char *suffix="";
    FILE *f=fopen("ints","r"); assert(f);
    RUN("f-d",131072,r=fscanf(f,"%d",&i32),r==1&&i32==12345);
    fclose(f);f=fopen("longs","r");assert(f);
    RUN("f-ld",131072,r=fscanf(f,"%ld",&i64),r==1&&i64==123456789012345L);
    fclose(f);f=fopen("dbls","r");assert(f);
    RUN("f-lf",65536,r=fscanf(f,"%lf",&d),r==1&&d==3.14159265);
    fclose(f);
    RUN("s-d",262144,r=sscanf("12345!","%d",&i32),r==1&&i32==12345);
    RUN("s-ld",262144,r=sscanf("123456789012345!","%ld",&i64),r==1&&i64==123456789012345L);
    RUN("s-lf",65536,r=sscanf("3.14159265!","%lf",&d),r==1&&d==3.14159265);
    RUN("short",131072,d=strtod("3.14159265!",&end),d==3.14159265&&*end=='!');
    RUN("long",8192,d=strtod("3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798214808651!",&end),d==3.141592653589793&&*end=='!');
    long double l=0;
    RUN("s-Lf",32768,r=sscanf("3.14159265!","%Lf",&l),r==1&&l==3.14159265L);
    RUN("s-La",32768,r=sscanf("0x1.abcdef012345p-10!","%La",&l),r==1&&l==0x1.abcdef012345p-10L);
    return 0;
}
'''
bracket=os.environ.get('TRIAL','').startswith(('bracket','baseline'))
if bracket:
    code=code.replace('    return 0;\n}',r'''    RUN("dec80-short",32768,l=strtold("3.14159265!",&end),l==3.14159265L&&*end=='!');
    RUN("hex80",32768,l=strtold("0x1.abcdef012345p-10!",&end),l==0x1.abcdef012345p-10L&&*end=='!');
    RUN("dec80-wide",1024,l=strtold("3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798214808651!",&end),l==3.141592653589793238462643383279502884L&&*end=='!');
    RUN("dec80-exp",256,l=strtold("1.3750012345e-300!",&end),l==1.3750012345e-300L&&*end=='!');
    return 0;
}''')
cohorts=os.environ.get('EXTRA_COHORTS')=='1'
if cohorts:
    code='#include <fenv.h>\n'+code.replace('    return 0;\n}',r'''    RUN("strtod-19",131072,d=strtod("1234567890123456789e-18!",&end),d==0x1.3c0ca428c59fbp+0&&*end=='!');
    RUN("strtod-hex",32768,d=strtod("0x1.abcdef012345p-10!",&end),d==0x1.abcdef012345p-10&&*end=='!');
    RUN("strtod-subnormal",1024,d=strtod("2.225073858507201e-308!",&end),d==0x0.fffffffffffffp-1022&&*end=='!');
    assert(fesetround(FE_DOWNWARD)==0);
    RUN("strtod-down",32768,d=strtod("1.1!",&end),d==0x1.1999999999999p+0&&*end=='!');
    assert(fesetround(FE_TONEAREST)==0);
    return 0;
}''')
b80 = os.environ.get('RING80_19') == '1'
if b80:
    code=code.replace('    return 0;\n}',r'''    RUN("dec80-19",32768,l=strtold("1234567890123456789e-18!",&end),l==1.234567890123456789L&&*end=='!');
    RUN("s-Lf-19",32768,r=sscanf("1234567890123456789e-18!","%Lf",&l),r==1&&l==1.234567890123456789L);
    return 0;
}''')
numeric = os.environ.get('NUMERIC_COHORTS') == '1'
if numeric:
    code=code.replace('    return 0;\n}',r'''    float ff=0;
    int used=-1;
    RUN("s-f-exp",32768,r=sscanf("1.3750012345e-30!","%f%n",&ff,&used),r==1&&ff==1.3750012345e-30f&&used==16);
    RUN("s-lf-exp",32768,r=sscanf("1.3750012345e-300!","%lf%n",&d,&used),r==1&&d==1.3750012345e-300&&used==17);
    RUN("strtof-exp",32768,ff=strtof("1.3750012345e-30!",&end),ff==1.3750012345e-30f&&*end=='!');
    RUN("s-suppress-exact",32768,r=sscanf("16777217!","%*f%n",&used),r==0&&used==8);
    RUN("s-special-inf",32768,r=sscanf("-InFiNiTy!","%f%n",&ff,&used),r==1&&ff==-__builtin_inff()&&used==9);
    RUN("s-special-nan",32768,r=sscanf("NaN(test_1)!","%f%n",&ff,&used),r==1&&ff!=ff&&used==11);
    RUN("s-suppress-frac",32768,r=sscanf("3.14159265!","%*f%n",&used),r==0&&used==10);
    f=fopen("dbls","r"); assert(f);
    RUN("f-suppress-frac",65536,r=fscanf(f," %*f%n",&used),r==0&&used>=10);
    fclose(f);f=fopen("infs","r"); assert(f);
    RUN("f-special-inf",65536,r=fscanf(f,"%f%n",&ff,&used),r==1&&ff==-__builtin_inff()&&used>=9);
    fclose(f);f=fopen("nans","r"); assert(f);
    RUN("f-special-nan",65536,r=fscanf(f,"%f%n",&ff,&used),r==1&&ff!=ff&&used>=11);
    fclose(f);
    return 0;
}''')
if os.environ.get('RING_DRAFT_PROBE')=='1':
    marker='    RUN("long",8192,'
    assert code.count(marker)==1
    code=code.replace(marker,r'''    if (!timed) {
        const char *literal="3.14159265358979323846264338327950288419716939937510582097494459230781640628620899862803482534211706798214808651!";
        double t=strtod(literal,&end);
        unsigned long raw;
        memcpy(&raw,&t,sizeof raw);
        fprintf(stderr,"DRAFT-PROBE strtod %016lx end=%td token=%02x\n",raw,end-literal,(unsigned char)*end);
        long double v=strtold(literal,&end);
        unsigned char bytes[10];
        memcpy(bytes,&v,10);
        fprintf(stderr,"DRAFT-PROBE strtold ");
        for (int j=9;j>=0;j--) fprintf(stderr,"%02x",(unsigned)bytes[j]);
        fprintf(stderr," end=%td token=%02x\n",end-literal,(unsigned char)*end);
    }
'''+marker)
for p,v in [('ints',b'12345\n'),('longs',b'123456789012345\n'),('dbls',b'3.14159265\n'),('infs',b'-InFiNiTy\n'),('nans',b'NaN(test_1)\n')]: Path(p).write_bytes(v*131072)
Path('pair.c').write_text(code)
link('pair.c')
base_order='bvmgpa' if prior else 'bvmg'
if numeric and os.uname().machine=='aarch64':
    # The runner's glibc scanf does not consume NaN payloads like pinned musl.
    base_order=base_order.replace('g','')
else:
    run(*cc,'-D__NO_INLINE__','-U_FORTIFY_SOURCE','-static','-no-pie','pair.c','-lm','-o','g')
order=base_order
print('PAIRED-ORDER',order,flush=True)
if prior:
    print('::notice title=cpu::'+next((l for l in Path('/proc/cpuinfo').read_text().splitlines() if l.startswith(('model name','CPU part'))),os.uname().machine))
    for x in 'bpv':
        names=('vfscanf','vsscanf','sscanf','fscanf','__velc_scan_limbs','strtod','strtold')
        lines=[x+' '+l for l in run('nm','-SC',x).splitlines() if l.split()[-1] in names]
        print('::notice title=layout::'+'%0A'.join(lines))
    if os.uname().machine=='x86_64':print('::notice title=scan.o identical::'+str(libs[0].joinpath('scan.o').read_bytes()==libs[2].joinpath('scan.o').read_bytes()==libs[3].joinpath('scan.o').read_bytes()))
if prior: shutil.copy2('p', 'a')
if os.environ.get('SCAN_PACK_WRONG')=='1':
    assert numeric and prior
    assert len({run('./'+x) for x in order if x!='v'})==1
    wrong=subprocess.run(['./v'],text=True,capture_output=True,timeout=120)
    assert wrong.returncode==-6 and 'ff==-__builtin_inff()&&used==9' in wrong.stderr, wrong.stderr
    print('PASS byte-shift mutation rejected by live mixed-case infinity result and end-count check',flush=True)
    raise SystemExit(0)
checks=[run('./'+x) for x in order]
assert len(set(checks))==1 and checks[0].count(' OK ')==(14 if bracket else 10)+4*cohorts+2*b80+10*numeric,checks
print('CHECKED',checks[0],flush=True)
rows={line.split()[0]:{x:[] for x in order} for line in checks[0].splitlines()}
rounds=8*len(order)
for i in range(rounds):
    if i==rounds//2:order=order[0]+order[:0:-1]
    for x in order:
        for line in run('./'+x,'time').splitlines():
            name,ns,n=line.split(); rows[name][x].append(int(ns)/int(n))
    order=order[1:]+order[0]
order=base_order
for name,times in rows.items():
    assert all(len(t)==rounds and min(t)>1 for t in times.values())
    if name in ('s-Lf','dec80-short','short','long','f-d','f-ld','f-lf','s-d','s-ld','s-lf'):
        for x in order:print('SAMPLES',name,x,*(round(n,2) for n in times[x]),flush=True)
    ratios=[v/b for v,b in zip(times['v'],times['b'])]
    line=' '.join(map(str,['NS',name,*[round(statistics.median(times[x]),3) for x in order], 'paired',*[round(q,4) for q in statistics.quantiles(ratios,method='inclusive')]]))
    if prior:
        r=[v/p for v,p in zip(times['v'],times['p'])];line+=' v/prior '+' '.join(str(round(q,4)) for q in statistics.quantiles(r,method='inclusive'))
    r=[v/m for v,m in zip(times['v'],times['m'])];line+=' v/musl '+' '.join(str(round(q,4)) for q in statistics.quantiles(r,method='inclusive'))
    if prior:
        line+=' AA '+' '.join(str(round(q,4)) for q in statistics.quantiles([a/p for a,p in zip(times['a'],times['p'])],method='inclusive'))
    summary.append(line); print(line,flush=True)
print('::notice title=result '+os.environ.get('TRIAL',os.uname().machine)+'::'+'%0A'.join(summary),flush=True)
