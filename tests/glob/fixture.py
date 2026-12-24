from pathlib import Path
import sys
t=Path(sys.argv[1]); t.mkdir()
for name in ['dir1','dir2','dir3','a-file','literal*','foo[','abc','A1','x','*.o','.hidden']:
 p=t/name
 if name.startswith('dir'):
  p.mkdir();(p/'nested').mkdir()
  for leaf in ['x34.o','x42.o','bac1','.hidden','h']: (p/leaf).touch()
  (p/'nested'/'xx').touch()
 else:p.touch()
(t/'broken').symlink_to('absent');(t/'link').symlink_to('dir2')
p=t
for i in range(34):p=p/'d1';p.mkdir()
(p/'xx').touch()
