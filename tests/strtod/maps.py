import re, collections
from pathlib import Path
s = Path('run.py').read_text().split('with tempfile.TemporaryDirectory()')[0]
exec(s.replace("'-Wl,--build-id=none'", "'-Wl,--build-id=none', '-Wl,-Map=' + exe + '.map,--cref,--emit-relocs'"))
Path('main.c').write_text('int main(void){return 0;}\n')
for root in ('fscanf','sscanf'):
    link('main.c',[root])
    for exe in 'vm':
        run('./'+exe)
        print('LINK',os.uname().machine,root,exe,run('size',exe).splitlines()[-1])
        print('SECTIONS',[(r.split()[0],r.split()[1]) for r in run('size','-A',exe).splitlines() if r.startswith(('.text','.rodata','.eh_frame','.data','.got'))])
        refs=collections.defaultdict(set)
        for r in run('objdump','-drC',exe).splitlines():
            if re.match('^[a-f0-9]+ <',r): caller=r.split('<',1)[1][:-2]
            if '\tR_' in r:
                ref=re.split('[+-]0x',r.split(None,2)[-1])[0]
                refs[ref].add(caller)
        seen=set()
        for r in reversed(run('nm','-SC','--size-sort',exe).splitlines()):
            addr,n,k,name=r.split(None,3)
            size=int(n,16)
            if addr in seen or k not in 'tTwWrR' or size < (140 if k in 'rR' else 300): continue
            seen.add(addr)
            print('SYM',size,k,name,'<-',','.join(sorted(refs[name])[:5]))
        print('CHECK', [r for r in run('nm','-C',exe).splitlines() if re.search('panic|printf|::fmt::',r)])
        rows=Path(exe+'.map').read_text().splitlines()
        part=collections.Counter()
        for i,r in enumerate(rows):
            m=re.match(r'\s+0x[0-9a-f]+\s+0x([0-9a-f]+)\s+.*\.a\(([^)]+)\)',r)
            if not m: continue
            sec=(r if r.startswith(' .') else rows[i-1]).split()[0]
            n=int(m[1],16)
            if sec.startswith(('.rodata','.text','.eh_frame')):
                part[m[2].split('.')[0].split('-')[0]]+=n
            if sec.startswith('.rodata') and n>=96: print('RO',n,m[2],sec)
        print('TOP',part.most_common(16))
        for r in rows[:350]:
            if re.search('scan_float|scan_limbs|binary80|floatscan|intscan|numeric|compact_plan|interpret|vfscanf|vsscanf',r): print('MAP',r.strip())
        print('END',root,exe,flush=True)
