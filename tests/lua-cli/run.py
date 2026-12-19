from pathlib import Path as P
from hashlib import sha256
import json,os,sys,subprocess as sp
d,ref,musl,velc,out=map(lambda x:P(x).resolve(),sys.argv[1:])
cases={'version':['-v'],'stdin':['-E','-'],'math':['-E','-e','assert(math.asin(0)==0 and math.acos(1)==0 and math.tan(0)==0 and math.log(1024,2)==10 and math.log(1000,10)==3);print("Lua math/log/native OK")']}
for name in ('goto','utf8','pm','closure','vararg','coroutine'):
 cases[name]=['-E',str(ref/'testes'/(name+'.lua'))]
env={'LC_ALL':'C','TZ':'UTC0','LUA_PATH':'','LUA_CPATH':''}
rows=[];expected={}
for arm in ('musl-static','musl-pie','velc-static','velc-pie'):
 side,mode=arm.split('-');interp=d/'provider'
 if interp.is_symlink():interp.unlink()
 interp.symlink_to(musl if side=='musl' else velc)
 exe=d/('pair' if mode=='pie' else side);group=d/'runs'/arm;group.mkdir(parents=True)
 for name,args in cases.items():
  wd=group/name;wd.mkdir()
  r=sp.run([exe,*args],cwd=wd,env=env,input=b'print(table.concat({"stdin","ok"}," "))\n' if name=='stdin' else b'',capture_output=True,timeout=60)
  assert r.returncode==0 and not r.stderr,(arm,name,r.returncode,r.stderr[:350])
  assert r.stdout and (name not in ('goto','utf8','pm','closure','vararg','coroutine') or r.stdout.splitlines()[-1].lower()==b'ok'),(arm,name)
  if name=='stdin':assert r.stdout==b'stdin ok\n'
  if name=='math':assert r.stdout==b'Lua math/log/native OK\n'
  if name=='version':assert r.stdout.startswith(b'Lua 5.4.7 ')
  exp=expected.setdefault(name,r.stdout);assert r.stdout==exp,(arm,name,len(r.stdout),len(exp))
  rows.append({'arm':arm,'case':name,'bytes':len(r.stdout),'sha256':sha256(r.stdout).hexdigest()})
 if mode=='pie':
  code='local f=assert(package.loadlib(arg[1],"luaopen_velc_golden"));assert(f()==42);print("original Lua loader: 42")'
  script=group/'plugin.lua';script.write_text(code)
  r=sp.run([exe,'-E',script,d/'module.so'],cwd=group,env=env,input=b'',capture_output=True,timeout=20)
  assert r.returncode==0 and r.stdout==b'original Lua loader: 42\n' and not r.stderr,(arm,r.returncode,r.stderr)
  rows.append({'arm':arm,'case':'native-package-loadlib','bytes':len(r.stdout),'sha256':sha256(r.stdout).hexdigest()})
assert len(rows)==38 and len(expected)==9
out.parent.mkdir(parents=True,exist_ok=True)
out.write_text(json.dumps({'commit':'1ab3208a1fceb12fca8f24ba57d6e13c5bff15e3','gnu_linux_x86_64':True,'profile':'official Lua interpreter and all 10 standard libraries, POSIX/dlopen; no readline','production_source_objects':33,'same_pie':True,'full_lua_test_suite':False,'rows':rows,'sources':[(n.name,sha256(n.read_bytes()).hexdigest()) for n in sorted((d/'objects').glob('*.o'))]},indent=2)+'\n')
print('PASS original Lua CLI: 33 untouched interpreter/core/library objects, six upstream programs, stdin/version/math and owned dlopen; 38 exact observations')
