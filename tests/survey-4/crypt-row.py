from pathlib import Path
import importlib.util

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here/'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('CRYPT_MACHINE',p.arch,p.cpu)
for pad in (0,112):
    p.timing(f'crypt-pad{pad}',here/'crypt-row.c',13,expand=True,padding=pad)
    p.timing(f'extra-126-pad{pad}',here/'speed126-extra.c',36,expand=True,padding=pad)
