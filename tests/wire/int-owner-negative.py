"""Mutate only the named map section evidence, keeping the real ELF unchanged."""
import subprocess
import sys
import tempfile
from pathlib import Path
import re

checker, app, member, image, mapping, archive = sys.argv[1:]
s = Path(mapping).read_text()
rule = re.compile(r"(^[ \t]+\.text\.ns_get16[ \t\n]+)(0x[0-9a-f]+)([ \t]+0x[0-9a-f]+[ \t]+[^\n]+)\(net-ns_get16\.o\)", re.M)
assert len(rule.findall(s)) == 1
mods = [
    rule.sub(lambda m: m[1] + hex(int(m[2],16)+1) + m[3] + "(net-ns_get16.o)", s),
    rule.sub(lambda m: m[1] + m[2] + m[3] + "(net-ns_get32.o)", s),
]
with tempfile.TemporaryDirectory() as tmp:
    for j, bad in enumerate(mods):
        assert bad != s
        p = Path(tmp) / str(j)
        p.write_text(bad)
        r = subprocess.run([sys.executable, checker, app, member, image, str(p), archive],
                           capture_output=True, text=True)
        assert r.returncode and "wrong address/size or owner for ns_get16" in r.stderr, r
print("PASS rejects wrong address and member without changing actual ELF")
