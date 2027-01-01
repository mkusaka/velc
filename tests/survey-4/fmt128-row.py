from pathlib import Path
import importlib.util

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here/'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('FMT_MACHINE',p.arch,p.cpu)
for pad in (0,112):
    p.timing(f'fmt128-pad{pad}',here/'fmt128-row.c',13,expand=True,padding=pad)
    p.timing(f'survey-4-pad{pad}',here/'expanded.c',70,expand=True,padding=pad)
    p.timing(f'extra-122-pad{pad}',here/'speed122-extra.c',155,expand=True,padding=pad)
