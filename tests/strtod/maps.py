import re, collections, shutil
from pathlib import Path
assert all(shutil.which(x) for x in ('objdump','nm','gcc','size')) and Path('run.py').is_file()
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
        calls=collections.defaultdict(list)
        backs=collections.defaultdict(list)
        caller=''
        for r in run('objdump','-drC','--no-show-raw-insn',exe).splitlines():
            if re.match('^[a-f0-9]+ <',r): caller=r.split('<',1)[1][:-2]
            if re.match(r'^\s*[0-9a-f]+:\s+R_',r):
                ref=re.split('[+-]0x',r.split(None,2)[-1])[0]
                refs[ref].add(caller)
            elif m:=re.search(r'\b(?:callq?|bl|jmp|b)\s+[0-9a-f]+\s+<(.+)>$',r):
                if m[1]!=caller:refs[m[1]].add(caller)
            if m:=re.match(r'^\s*([0-9a-f]+):\s+(callq?|j\w+)\s+([0-9a-f]+) <(.+)>$',r):
                here,target=int(m[1],16),int(m[3],16)
                if m[2].startswith('call'):calls[caller].append((here,m[4]))
                elif target<here and caller in m[4]:backs[caller].append((target,here))
        seen=set()
        for r in reversed(run('nm','-SC','--size-sort',exe).splitlines()):
            addr,n,k,name=r.split(None,3)
            size=int(n,16)
            if addr in seen or k not in 'tTwWrR' or ('velc_strtod::' not in name and size < (140 if k in 'rR' else 300)): continue
            seen.add(addr)
            if exe=='v' and root=='sscanf' and ('velc_strtod::' in name or name=='__velc_scan_limbs') and size>700:
                a=int(addr,16)
                print('TOP calls',name,[(i-a,f.replace('velc_strtod::float_parse::','')) for i,f in calls[name]])
                print('TOP back',name,[(i-a,j-a) for i,j in backs[name] if j-i>60])
            print('SYM',size,k,name,'<-',','.join(sorted(refs[name])[:4]) if name in ('memcpy','memcmp','__mo_lookup','__velc_lctrans','__velc_stdio_exit','strlen','memset') else '')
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
        chunks=re.split(r'\n(?=\S+\.a\()', '\n'.join(rows).split('Discarded input sections')[0])
        for chunk in chunks:
            if re.search(r'\((?:mb-|velc_text-|velc_c-__mo_lookup|core-memcmp|core-bcmp|.*__velc_stdio_exit)',chunk[:200]):
                print('EDGE',re.sub(r'\S+\.a\(', '(', ' '.join(chunk.split()))[:200])
        for r in rows[:350]:
            if re.search('scan_float|scan_limbs|binary80|floatscan|intscan|numeric|compact_plan|interpret|vfscanf|vsscanf',r): print('MAP',r.strip())
        print('END',root,exe,flush=True)
