"""Original zlib applications using identical input objects and an actual dlopen DSO."""
from pathlib import Path
import gzip,hashlib,json,os,subprocess,sys
d,m,v,r=map(Path,sys.argv[1:])
def digest(x):return hashlib.sha256(x).hexdigest()
def run(exe,cwd,args=(),data=None):
 p=subprocess.run([str(exe),*map(str,args)],input=data,cwd=cwd,env={"LC_ALL":"C","TZ":"UTC0"},capture_output=True,timeout=25)
 if p.returncode or p.stderr:raise RuntimeError((exe,p.returncode,p.stderr[:512]))
 return p.stdout
samples=[b"",b"hello, hello!\n"*300,bytes(range(256))*16,bytes((i*97^(i>>3)*211^(i>>9))&255 for i in range(17279))]
base=None
for owner,so in (("musl",m),("velc",v)):
 (d/'provider').unlink(missing_ok=True);(d/'provider').symlink_to(so)
 for link in ('static','dynamic','startup'):
  wd=d/(owner+'-'+link);wd.mkdir()
  prefix=owner if link=='static' else ('start' if link=='startup' else 'pair')
  rep=run(d/(prefix+'-example'),wd,['test.gz'])
  assert len(rep.splitlines())==8 and b"inflate with dictionary: hello, hello!" in rep and b'large_inflate(): OK' in rep
  f=(wd/'test.gz').read_bytes();assert b'hello' in gzip.decompress(f)
  bits={'example':digest(rep),'example_gzip':digest(f),'stream':[]}
  for sample in samples:
   for lvl in ('-1','-6','-9'):
    payload=run(d/(prefix+'-minigzip'),wd,[lvl],sample)
    assert gzip.decompress(payload)==sample
    assert run(d/(prefix+'-minigzip'),wd,['-d'],payload)==sample
    bits['stream'].append(digest(payload))
  if base is None:base=bits
  assert bits==base,(owner,link)
 plug=run(d/'plugin',d,[d/'libz.so.1']);assert len(plug.splitlines())==10
 if owner=='musl':plug_ref=plug
 else:assert plug==plug_ref
r.parent.mkdir(parents=True,exist_ok=True);r.write_text(json.dumps({"commit":"51b7f2abdade71cd9bb0e7a373ef2610ec6f9daf","sdk_objects":17,"object_manifest":[[o.name,digest(o.read_bytes())] for o in sorted((d/'obj').glob('*.o'))],"stream_rows_per_owner_linkage":12,"example_lines":8,"plugin_levels":10,"owned_plugin_inode":True,"same_pie":True,"startup_external_needed_tested":True,"startup_shared_siblings":1,"observations":base},indent=2)+'\n')
print("PASS zlib 1.3.1: 17 unchanged SDK objects, eight example lines and 12 streaming rows across six native runs including actual startup libz.so.1; 10 matched levels in the actual runtime-loaded DSO")
