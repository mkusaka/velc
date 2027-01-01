import os
from pathlib import Path
import tempfile

from importlib.util import module_from_spec, spec_from_file_location
spec = spec_from_file_location('paired', Path(__file__).with_name('compare-paired.py'))
p = module_from_spec(spec)
spec.loader.exec_module(p)
src = Path(__file__).resolve().with_suffix('.c')
print('AB_MACHINE', p.arch, p.cpu)
with tempfile.TemporaryDirectory() as tmp:
    os.chdir(tmp)
    Path('empty.c').write_text('int main(void) { return 0; }\n')
    for name in ('mbstowcs', 'mbsrtowcs', 'mbsnrtowcs', 'wcstombs', 'wcsrtombs'):
        p.bind('empty.c', 'abcm', [], [name])
        print('AB_ELF', name, *[row.strip() for row in p.run('size','a','b','c','m').splitlines()[1:]], sep='\t')
os.chdir(p.root)
p.timing('mb-family', src, 550, expand=True)
print('AB_DONE', p.arch)
