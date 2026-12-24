"""Match external integer-converter ELF bindings and function identity groups."""
import itertools
import subprocess
import sys

entries = [prefix + kind for prefix in ("strto", "wcsto")
           for kind in ("l", "ll", "imax", "ul", "ull", "umax")]
main = entries + ["atoi", "atol", "atoll"]
aliases = {"__" + name + "_internal": name for name in entries[:6]}
expected = main + list(aliases)
links = {frozenset((a, n)) for a, n in aliases.items()}

def audit(binary, dynamic):
    cmd = ["readelf", "--dyn-syms" if dynamic else "--syms", "-W", binary]
    values = {}
    for line in subprocess.check_output(cmd, text=True).splitlines():
        cols = line.split()
        if len(cols) >= 8 and cols[7] in expected and cols[6] != "UND":
            name = cols[7]
            kind = ("FUNC", "WEAK" if name in aliases else "GLOBAL", "DEFAULT")
            assert tuple(cols[3:6]) == kind, (binary, name, cols[3:6])
            assert name not in values, (binary, name, "duplicate")
            values[name] = int(cols[1], 16)
    assert set(values) == set(expected), (binary, sorted(set(expected) - set(values)))
    observed = {frozenset((a, b)) for a, b in itertools.combinations(expected, 2)
                if values[a] == values[b]}
    return observed

if len(sys.argv) not in (5, 6):
    sys.exit("usage: address.py MUSL_SO VELC_SO MUSL_STATIC VELC_STATIC [OLD_VELC_SO]")
for binary, dynamic in zip(sys.argv[1:5], (True, True, False, False)):
    observed = audit(binary, dynamic)
    assert observed == links, (binary, observed - links, links - observed)
if len(sys.argv) == 6:
    before = audit(sys.argv[5], True)
    assert links <= before, (sys.argv[5], links - before)
    print(f"previous extra address pairs: {len(before - links)}")
print("21 ELF names, 15 distinct entries, exactly six weak aliases (static and dynamic)")
