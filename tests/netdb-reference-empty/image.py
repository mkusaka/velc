"""Verify the intentionally absent result/no-op in the actual x86-64 ELF bodies.
This scoped instruction-shape assertion is separate from a Verus proof.
"""
import re
import subprocess
import sys

def tool(*args):
    return subprocess.check_output(args, text=True)

empty = {"getnetent", "gethostent", "getservent", "getnetbyaddr", "getnetbyname"}
noops = {"sethostent", "endhostent", "setnetent", "endnetent", "setservent", "endservent"}
names = empty | noops
def admitted(name, ops):
    return ops == ["ret"] if name in noops else ops in (["xor eax,eax", "ret"], ["mov eax,0x0", "ret"])
assert not admitted("getnetbyname", ["ret"]) and not admitted("gethostent", ["mov eax,0x1", "ret"])
assert not admitted("sethostent", ["push rax", "ret"])
for filename in sys.argv[1:]:
    addresses = {}
    for line in tool("readelf", "-Ws", filename).splitlines():
        f = line.split()
        if len(f) == 8 and f[7] in names and f[6] != "UND":
            assert f[3:6] == ["FUNC", "WEAK" if f[7] in {"setnetent","endnetent"} else "GLOBAL", "DEFAULT"],(filename,f)
            addresses[f[7]] = (int(f[1],16),int(f[2]))
    assert addresses.keys() == names
    for name,(addr,size) in addresses.items():
        assert 0 < size <= 16
        lines = tool("objdump","-d","-M","intel","--no-show-raw-insn",
                     f"--start-address={addr}",f"--stop-address={addr+size}",filename).splitlines()
        ops = [" ".join(m[1].split()) for line in lines if (m:=re.match(r"^\s*[a-fA-F0-9]+:\s+(.+)$",line))]
        assert admitted(name,ops),(filename,name,ops)
print("PASS reference-empty ELF bodies: exact return-only / zero-result sequence; no database, syscall or memory access")
