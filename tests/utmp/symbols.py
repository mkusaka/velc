"""Exact LP64 ELF function owners, bindings and pinned address partition."""
import subprocess
import sys

groups = (
    ("endutxent", "endutent"),
    ("setutxent", "setutent"),
    ("getutxent", "getutent"),
    ("getutxid", "getutid"),
    ("getutxline", "getutline"),
    ("pututxline", "pututline"),
    ("updwtmpx", "updwtmp"),
    ("utmpxname", "utmpname"),
)
names = {n for pair in groups for n in pair}
for mode, path in zip(sys.argv[1::2], sys.argv[2::2], strict=True):
    options = "--dyn-syms" if mode == "dso" else "--syms"
    symbols = {}
    member = ""  # section numbers and addresses start again in each member of an archive
    for row in subprocess.check_output(["readelf", options, "-W", path], text=True).splitlines():
        if row.startswith("File: "):
            member = row
        fields = row.split()
        if len(fields)!=8 or not fields[0].endswith(":") or fields[-1] not in names:
            continue
        _, value, size, typ, bind, vis, ndx, name = fields
        if ndx == "UND":
            continue
        assert name not in symbols and typ=="FUNC" and vis=="DEFAULT" and int(size)>0, row
        symbols[name] = ((member, ndx), value, bind)
    assert set(symbols) == names, (path, set(symbols))
    for i, (a,b) in enumerate(groups):
        assert symbols[a][:2] == symbols[b][:2], (path,a,b)
        assert symbols[a][2] == ("WEAK" if i==7 else "GLOBAL") and symbols[b][2]=="WEAK"
    assert len({symbols[a][:2] for a,b in groups}) == 8, path
    if mode != "archive":
        continue
    # Inspect the actual selected x86-64 owner. Seven bodies consist only
    # of ret or xor eax,eax; ret. The eighth calls only the TLS errno
    # helper, then stores ENOTSUP and returns -1.
    import re
    bodies = {}
    current = None
    disasm = subprocess.check_output(["objdump", "-dr", path], text=True)
    for row in disasm.splitlines():
        label = re.fullmatch(r"[0-9a-f]+ <([^>]+)>:", row)
        if label:
            current = label[1] if label[1] in names else None
            if current:
                assert current not in bodies
                bodies[current] = ([], [])
        elif current and not row.strip():
            current = None
        elif current:
            fields = row.strip().split("\t")
            if len(fields)>2 and re.fullmatch(r"(?:[a-f0-9]{2}\s*)+",fields[1]):
                bodies[current][0].extend(fields[1].split())
            if re.search(r"\bR_X86_64_", row):
                bodies[current][1].append(row.split()[-1])
    for i,(a,b) in enumerate(groups):
        options = [bodies[n] for n in (a,b) if n in bodies]
        assert len(options)==1, (path,a,b)
        code, reloc = options[0]
        data = "".join(code)
        if i<7:
            expected = "c3" if i in (0,1,6) else "31c0c3"
            assert data==expected and not reloc, (path,a,data,reloc)
        else:
            assert len(reloc)==1 and re.fullmatch(r"_{2,3}errno_location-0x4",reloc[0]), reloc
            assert data in (
                "50ff1500000000c7005f000000b8ffffffff59c3",  # Rust PIC
                "4883ec08e800000000c7005f000000b8ffffffff4883c408c3",  # pinned
            ), (path,a,data)
