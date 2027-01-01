from pathlib import Path
import importlib.util

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here/'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('NET_MACHINE',p.arch,p.cpu)
for pad in (0,112):
    p.timing(f'extra-122-pad{pad}',here/'speed122-extra.c',155,expand=True,padding=pad)
