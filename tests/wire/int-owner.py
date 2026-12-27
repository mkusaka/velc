"""Check that all intended ELF entries actually came from the checked member."""
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

app, member, image, mapfile, archive = map(Path, sys.argv[1:])
names = {"ns_get16", "ns_get32", "ns_put16", "ns_put32"}


def fail(message):
    raise SystemExit(message)


def output(*cmd):
    return subprocess.check_output(cmd, text=True)


def symbols(path, name):
    return [line.split() for line in output("readelf", "-sW", str(path)).splitlines()
            if len(line.split()) >= 8 and line.split()[7] == name]


def definition(path, name):
    rows = symbols(path, name)
    if len(rows) != 1:
        fail(f"{path}: expected exactly one {name} definition")
    row = rows[0]
    if row[3:6] != ["FUNC", "GLOBAL", "DEFAULT"] or not row[6].isdigit() or int(row[2]) <= 0:
        fail(f"{path}: invalid {name} definition")
    return int(row[1], 16), int(row[2]), int(row[6])


mapping = mapfile.read_text()
elf = image.read_bytes()
if elf[:6] != b"\x7fELF\x02\x01":
    fail(f"{image}: expected ELF64 little-endian")
phoff = struct.unpack_from("<Q", elf, 32)[0]
step, count = struct.unpack_from("<HH", elf, 54)
segments = [struct.unpack_from("<IIQQQQQQ", elf, phoff + step*i) for i in range(count)]
sections = output("readelf", "-SW", str(member))
with tempfile.TemporaryDirectory() as temp:
    for name in sorted(names):
        imports = symbols(app, name)
        refs = output("readelf", "-rW", str(app))
        if len(imports) != 1 or imports[0][4:7] != ["GLOBAL", "DEFAULT", "UND"] or not re.search(
                rf"\bR_X86_64_(?:PLT32|PC32)\s+\S+\s+{name}\s", refs):
            fail(f"{app}: missing exact call relocation for {name}")
        off, size, index = definition(member, name)
        addr, executable_size, _ = definition(image, name)
        section = ".text." + name
        if off != 0 or executable_size != size or not re.search(
                rf"^\s*\[\s*{index}\]\s+{re.escape(section)}\s+\S+\s+\S+\s+\S+\s+0*{size:x}\s",
                sections, re.M):
            fail(f"{member}: {name} does not occupy its exact positive-sized section")
        pattern = rf"^[ \t]+{re.escape(section)}[ \t\n]+(0x[0-9a-f]+)[ \t]+(0x[0-9a-f]+)[ \t]+([^\n]+)"
        owners = re.findall(pattern, mapping, re.M)
        if len(owners) != 1 or owners[0][2].strip() != str(archive.resolve()) + f"(net-{name}.o)" or (
                int(owners[0][0], 16), int(owners[0][1], 16)) != (addr, size):
            fail(f"{mapfile}: wrong address/size or owner for {name}")
        dst = Path(temp) / name
        subprocess.run(["objcopy", "--dump-section", f"{section}={dst}", str(member),
                        str(Path(temp) / "unused.o")], check=True)
        payload = dst.read_bytes()
        if len(payload) != size:
            fail(f"{member}: wrong section byte length for {name}")
        regions = [(offset + addr - vaddr) for typ, flags, offset, vaddr, _, filesz, _, _ in segments
                   if typ == 1 and flags & 1 and vaddr <= addr and addr + size <= vaddr + filesz]
        if len(regions) != 1 or elf[regions[0]:regions[0]+size] != payload:
            fail(f"{image}: executable bytes do not match the archive owner for {name}")
