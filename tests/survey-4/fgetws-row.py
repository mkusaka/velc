from pathlib import Path
import importlib.util

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here/'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('FGETWS_MACHINE',p.arch,p.cpu)
for pad in (0,112):
    p.timing(f'fgetws-pad{pad}',here/'fgetws-row.c',15,expand=True,padding=pad)
    p.timing(f'extra-126-pad{pad}',here/'speed126-extra.c',36,expand=True,padding=pad)
    p.timing(f'dlsym-static-pad{pad}',here/'dlsym-static-row.c',1,expand=True,padding=pad)
