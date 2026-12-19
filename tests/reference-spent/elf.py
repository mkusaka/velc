import subprocess,sys,collections
names={'gethostid','getspent','setspent','endspent','lckpwdf','ulckpwdf'}
for i,p in enumerate(sys.argv[1:]):
 rows=collections.defaultdict(set); got=set()
 for l in subprocess.check_output(['readelf','--dyn-syms' if i<2 else '-s','-W',p],text=True).splitlines():
  s=l.split()
  if len(s)<8 or not s[0].endswith(':') or s[6]=='UND':continue
  if s[3]=='FUNC' and s[4] in ('GLOBAL','WEAK') and s[5]=='DEFAULT':
   rows[s[1]].add(s[7])
  if s[7] in names:
   assert s[3:6]==['FUNC','GLOBAL','DEFAULT'],(p,s)
   got.add(s[7])
 assert got==names
 for a in rows.values():
  if a & names: assert len(a)==1,(p,a)
 print(('musl DSO','velc DSO','musl static','velc static')[i]+': six distinct strong functions; no public co-address')
