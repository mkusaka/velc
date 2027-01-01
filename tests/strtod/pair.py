from pathlib import Path
import os, statistics, hashlib, shutil
s=Path('run.py').read_text().split('with tempfile.TemporaryDirectory()')[0]
prior=os.environ.get('PRIOR')
s=s.replace("'-o', exe,", "'-Wl,-Map='+exe+'.map', '-o', exe,")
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
        if x == 'p': assert Path('p').read_bytes() == Path('v').read_bytes(), name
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
