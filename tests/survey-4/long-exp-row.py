from pathlib import Path
import importlib.util

here = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('paired', here/'compare-paired.py')
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
print('SCAN_MACHINE',p.arch,p.cpu)
for pad in (0,112):
    p.timing(f'long-exp-pad{pad}',here/'long-exp-row.c',1,expand=True,padding=pad)
