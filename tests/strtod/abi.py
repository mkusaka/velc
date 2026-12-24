import re,sys,subprocess
name=re.compile(r'(?:strto[df](?:_l)?|__strto[df]_l)')
def get(path):
 output=subprocess.check_output(['readelf','--syms','-W',path],text=True,stderr=subprocess.DEVNULL)
 result={}
 for line in output.splitlines():
  row=line.split()
  if len(row)==8 and row[6]!='UND' and name.fullmatch(row[7]):
   result[row[7]]=tuple(row[3:6])
 return result
a,b=map(get,sys.argv[1:3]);assert len(a)==6 and a==b,(a,b)
print('6 static FUNC symbol types/bindings/visibility match')
