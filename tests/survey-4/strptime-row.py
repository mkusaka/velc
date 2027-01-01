from pathlib import Path
import importlib.util

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here/'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('STRPTIME_MACHINE',p.arch,p.cpu)
for pad in (0,112):
    p.timing(f'strptime-pad{pad}',here/'strptime-row.c',12,expand=True,padding=pad)
