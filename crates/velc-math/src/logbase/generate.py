import hashlib,re,struct,subprocess,sys
from pathlib import Path
root=Path(sys.argv[1]);rev="9fa28ece75d8a2191de7c5bb53bed224c5947417"
out=['// Copyright (c) 2017-2018 Arm Limited; SPDX-License-Identifier: MIT.', '// Generated from pinned log2 data, by generate.py.']
for fn,defs in [('log2_data.c',[('invln2hi','INV_HI',1),('invln2lo','INV_LO',1),('poly1','NEAR',10),('poly','R64',6),('tab','T64',128),('tab2','T264',128)]),('log2f_data.c',[('tab','T32',32),('poly','R32',4)])]:
 rel='src/math/'+fn
 raw=subprocess.check_output(['git','-C',root,'show',f'{rev}:{rel}']);assert raw==(root/rel).read_bytes()
 out.append('// SHA256 '+hashlib.sha256(raw).hexdigest()+' '+rel)
 text=re.sub(r'//[^\n]*|/\*.*?\*/','',raw.decode(),flags=re.S)
 for name,sym,n in defs:
  at=re.search(r'\.'+name+r'\s*=\s*',text).end()
  if text[at]=='{':
   depth=1;z=at+1
   while depth:
    depth+=(text[z]=='{')-(text[z]=='}');z+=1
   fragment=text[at:z]
  else:fragment=text[at:text.index(',',at)]
  words=[struct.unpack('>Q',struct.pack('>d',float.fromhex(v)))[0] for v in re.findall(r'[-+]?0x(?:[\da-f]+(?:\.[\da-f]*)?|\.[\da-f]+)p[+-]?\d+',fragment,flags=re.I)]
  assert len(words)==n, (name,len(words),n)
  out.append(f'pub(super) const {sym}: [u64; {n}] = [')
  out.extend('    '+', '.join(f'0x{w:016x}' for w in words[i:i+4])+',' for i in range(0,n,4))
  out.append('];')
Path('table.rs').write_text('\n'.join(out)+'\n')
