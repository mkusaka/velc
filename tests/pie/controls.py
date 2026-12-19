"""Validate default static-PIE startup and rejection on disposable test inputs."""
import os
from pathlib import Path
import select
import struct
import subprocess
import sys
import tempfile

path = Path(sys.argv[1]).resolve()
data = path.read_bytes()
env = {"PIE_PROBE": "yes"}

def check(ok, label):
    if not ok:
        raise SystemExit("PIE control: " + label)

def unpack(fmt, pos):
    return struct.unpack_from("<"+fmt, data, pos)

phoff, = unpack("Q", 32)
entsize, count = unpack("HH", 54)
phdrs = [unpack("IIQQQQQQ", phoff + entsize*i) for i in range(count)]
loads = [h for h in phdrs if h[0]==1]
dyn, = [h for h in phdrs if h[0]==2]
relro, = [h for h in phdrs if h[0]==0x6474e552]
check(not any(h[0]==3 for h in phdrs), "unexpected PT_INTERP")
check(not any(h[1]&3==3 for h in loads), "writable executable segment")
tags = {}
for off in range(dyn[2],dyn[2]+dyn[5],16):
    kind,value = unpack("QQ",off)
    if not kind:
        break
    tags[kind] = (off,value)
check(1 not in tags and tags[9][1]==24, "DT_NEEDED or non-native RELA")
ro, = [h for h in loads if h[3]==0 and h[1]==4]
table = tags[7][1]
length = tags[8][1]
check(ro[2]==0 and table+length<=ro[5] and length>0 and length%24==0, "RELA layout")
check(all(unpack("Q",pos+8)==(8,) for pos in range(table,table+length,24)),
      "non-relative, symbolic or resolver relocation")

# Query only an explicitly started, blocked local fixture. Validate the actual
# post-bootstrap VM permissions rather than assuming that PT_GNU_RELRO worked.
proc = subprocess.Popen([path,"probe"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE, env=env)
try:
    check(bool(select.select([proc.stdout],[],[],5)[0]), "startup timeout")
    check(proc.stdout.read(1)==b"R", "startup handshake")
    rows = []
    for line in Path(f"/proc/{proc.pid}/maps").read_text().splitlines():
        parts=line.split(maxsplit=5)
        if len(parts)!=6 or int(parts[4])!=path.stat().st_ino or parts[5]!=str(path):
            continue
        low,high=map(lambda a:int(a,16),parts[0].split("-"))
        rows.append((low,high,parts[1],int(parts[2],16)))
    base, = [lo for lo,_,_,off in rows if off==0]
    check(base>0 and all(not ("x" in p and "w" in p) for _,_,p,_ in rows),
          "image mapping")
    begin = base + relro[3]//4096*4096
    end = base + relro[3] + relro[6]
    check(begin<end and end%4096==0, "RELRO geometry")
    for page in range(begin,end,4096):
        check(any(lo<=page and page+4096<=hi and p.startswith("r--") for lo,hi,p,_ in rows),
              "unprotected RELRO page")
    out, err = proc.communicate(input=b"G",timeout=5)
    check((proc.returncode,out,err)==(39,b"static PIE\ndtor\n",b""), "post-RELRO execution")
finally:
    if proc.poll() is None:
        proc.kill()
        proc.wait()

# Only change our own disposable smoke ELF. None of these should reach a
# constructor: the designated rcrt1 reports unsupported input with _Exit(127).
changes = {
    "unknown-format": (tags[9][0]+8, 0),
    "truncated-table": (tags[8][0]+8, length-1),
    "needed": (tags[9][0], 1),
    "relr": (tags[9][0], 36),
    "symbolic": (table+8, 8+(1<<32)),
    "read-only-target": (table, table),
    "dynamic-target": (table, dyn[3]),
}
with tempfile.TemporaryDirectory(dir=path.parent) as directory:
    for key,(offset,value) in changes.items():
        variant = bytearray(data)
        struct.pack_into("<Q",variant,offset,value)
        probe=Path(directory)/key
        probe.write_bytes(variant)
        os.chmod(probe,0o700)
        result=subprocess.run([probe,"normal"],capture_output=True,timeout=5,env=env)
        check((result.returncode,result.stdout,result.stderr)==(127,b"",b""), key)
print("PASS static PIE controls: read-only runtime RELRO, W^X, seven unsupported image checks")
