#!/usr/bin/env python3
"""Group missing ELF names by the pinned musl archive's byte-identical compiled object. No runtime calls."""
import argparse,collections,hashlib,json,subprocess
from pathlib import Path
def sha(data):return hashlib.sha256(data).hexdigest()
def members(path):
 data=path.read_bytes()
 if not data.startswith(b'!<arch>\n'):raise ValueError('reference is not a regular GNU archive')
 i=8;longs=b''
 while i<len(data):
  h=data[i:i+60];assert len(h)==60 and h[58:]==b'`\n'
  n=int(h[48:58]);b=data[i+60:i+60+n];assert len(b)==n
  i+=60+n+(n%2);k=h[:16].rstrip()
  if k==b'//':longs=b;continue
  if k in (b'/',b'/SYM64/'):continue
  if k.startswith(b'/') and k[1:].isdigit():
   start=int(k[1:]);end=longs.index(b'/\n',start);k=longs[start:end]
  else:k=k.removesuffix(b'/')
  assert k and not k.startswith(b'#1/') and b'/' not in k
  yield k.decode(),sha(b)
 assert i==len(data)
def main():
 ap=argparse.ArgumentParser();ap.add_argument('gaps',type=Path);ap.add_argument('pinned_archive',type=Path);ap.add_argument('pinned_build_obj',type=Path);ap.add_argument('candidate_archive',type=Path);args=ap.parse_args()
 audit=json.loads(args.gaps.read_bytes());surfs=audit['surfaces']
 candidate=json.loads((args.gaps.parent/'candidate.json').read_bytes())['surfaces']
 reference=json.loads((args.gaps.parent/'reference'/'symbols.json').read_bytes())['surfaces']
 assert sha(args.pinned_archive.read_bytes())==reference['static']['sha256'], 'different reference archive than ABI audit'
 assert sha(args.candidate_archive.read_bytes())==candidate['static']['sha256'], 'different candidate archive than ABI audit'
 for surface in ('static','dynamic'):
  assert set(surfs[surface]['missing'])==set(reference[surface]['symbols'])-set(candidate[surface]['symbols']),surface
 entries=collections.Counter(members(args.pinned_archive));roots=args.pinned_build_obj.resolve();good={}
 for p in roots.rglob('*'):
  if p.suffix not in ('.lo','.o') or not p.is_file():continue
  h=sha(p.read_bytes());key=(p.name,h)
  if key not in entries: continue
  rel=p.relative_to(roots);good[p]=(rel.parts[1] if len(rel.parts)>2 and rel.parts[0]=='src' else rel.parts[0],p.name,h)
 if not good:raise ValueError('no object bytes match the supplied reference archive')
 owners=collections.defaultdict(set)
 paths=sorted(good)
 for i in range(0,len(paths),100):
  for line in subprocess.run(['nm','-A','-P','-g','--defined-only',*paths[i:i+100]],check=True,text=True,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL).stdout.splitlines():
   p,sep,row=line.partition(': ');parts=row.split()
   if not sep or len(parts)<2:continue
   owners[parts[0]].add(good[Path(p)])
 sets={name:set(surfs[name]['missing']) for name in ('static','dynamic')}
 matched_keys={(x[1],x[2]) for x in good.values()}
 assert all(k in matched_keys for k in entries), 'incomplete byte-identical reference object closure'
 report={'scope':'Missing symbol names only on this exact x86-64 reference and audited build. Categories are reference source directories, not new conformance, effort or security claims. Unresolved/ambiguous provenance is explicit.','reference_archive_sha256':sha(args.pinned_archive.read_bytes()),'candidate_archive_sha256':sha(args.candidate_archive.read_bytes()),'matched_archive_member_instances':sum(v for k,v in entries.items() if k in matched_keys),'archive_member_instances':sum(entries.values()),'families':{},'names':{}}
 families=collections.defaultdict(lambda:dict(static=0,dynamic=0))
 for n in sorted(sets['static']|sets['dynamic']):
  o=sorted(owners[n]);cat={v[0] for v in o};fam=next(iter(cat)) if len(cat)==1 else ('multiple verified families' if cat else 'not in verified reference static members')
  row={'family':fam,'surfaces':[k for k,v in sets.items() if n in v],'objects':[{'family':f,'member':m,'sha256':h} for f,m,h in o]};report['names'][n]=row
  for k in row['surfaces']:families[fam][k]+=1
 for k,v in sets.items():
  assert sum(q[k] for q in families.values())==len(v) and surfs[k]['reference_symbols']-len(v)+len(surfs[k]['extra'])==surfs[k]['candidate_symbols']
 report['families']=dict(sorted(families.items()));print(json.dumps(report,indent=2,sort_keys=True))
if __name__=='__main__':main()
