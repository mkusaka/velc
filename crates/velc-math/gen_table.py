"""Reproduce exact binary64 constants from the pinned Arm MIT scalar C source. No build-time C access."""
import sys,re,struct,hashlib,subprocess
from pathlib import Path
m=Path(sys.argv[1]);base='9fa28ece75d8a2191de7c5bb53bed224c5947417'
rel='src/math/log_data.c'
b=subprocess.check_output(['git','-C',m,'show',f'{base}:{rel}'])
assert b==(m/rel).read_bytes()
s=re.sub(r'//[^\n]*|/\*.*?\*/','',b.decode(),flags=re.S)
def vals(name,n):
 a=s.index('.'+name+' =');z=s.index('},',a)+1 if name in ('poly','poly1') else a
 if name in ('tab','tab2'):
  z=s.index('\n},',a) if '\n},' in s[a:] else s.index('\n}',a)
 if name[:3]=='ln2':z=s.index(',',a)
 w=re.findall(r'[-+]?0x(?:[\da-f]+(?:\.[\da-f]*)?|\.[\da-f]+)p[+-]?\d+',s[a:z],flags=re.I)
 assert len(w)==n,(name,len(w),n)
 return [struct.unpack('>Q',struct.pack('>d',float.fromhex(v)))[0] for v in w]
q=['// Data for binary64 log. Copyright (c) 2018, Arm Limited. SPDX-License-Identifier: MIT.','// Generated offline by gen_table.py; no runtime dependency on the reference.','// Source data SHA-256 '+hashlib.sha256(b).hexdigest()]
for name,n in [('ln2hi',1),('ln2lo',1),('poly',5),('poly1',11),('tab',256),('tab2',256)]:
 w=vals(name,n);q+=['#[rustfmt::skip]',f'pub const {name.upper()}: [u64; {n}] = [',*['    '+', '.join(f'0x{x:016x}' for x in w[i:i+4])+',' for i in range(0,n,4)],'];']
(Path(__file__).parent/'src/log/table.rs').write_text('\n'.join(q)+'\n')
