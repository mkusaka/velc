#!/usr/bin/env python3
"""Compare the time zone functions with musl over TZ values and zone files."""
import argparse
import difflib
import itertools
import json
import pathlib
import platform
import random
import struct
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ZONEINFO = pathlib.Path("/usr/share/zoneinfo")
# Month numbers outside 1 to 12 are left out: musl reads outside a table.
RULES = """(unset)

UTC
UTC0
GMT0
:
::
:UTC0
:Asia/Tokyo
Asia/Tokyo
Europe/London
America/New_York
Asia//Tokyo
Asia/
Asia
/
.
..
./zone
zone
./missing
/no/such
/dev/null
/etc
/etc/localtime
:/etc/localtime
../zoneinfo/UTC
Asia/To.kyo
bad name
JST-9
JST+9
JST9
JST-09
JST-9:30
JST-9:30:15
JST-24
JST-25
JST-167
JST-168
JST-9999
JST
JS
J
JS-9
<+09>-9
<+0330>-3:30<+0430>,J79/24,J263/24
<>-9
<abc
<abc>
<a>1
<abcdefghijklmnop>-3
ABCDEFGHIJKLMNOP-3
EST5EDT
EST5EDT4
EST5EDT,
EST5EDT,M3.2.0
EST5EDT,M3.2.0,M11.1.0
EST5EDT,M3.2.0/2,M11.1.0/2
EST5EDT4,M3.2.0/02:00:00,M11.1.0/02:00:00
EST5EDT,M3.2.0,M11.1.0junk
EST5EDT,M3.6.0,M11.0.0
EST5EDT,M3.2.7,M11.1.9
EST5EDT,0/0,J365/25
EST5EDT,0,365
EST5EDT,J1,J365
EST5EDT,J60,300
EST5EDT,59/-3,300/26
EST5EDT,M3.2.0/-167,M11.1.0/167
EST5EDT,M3.3551.0,M11.1.0
EST5EDT,M3.3552.0,M11.1.0
EST5EDT,M1.5000.0,M11.1.0
EST5EDT,M3.2.0,M11.4294967295.3
EST5EDT,M3.2.2147483647,M11.5.2147483648
EST5EDT,M3.5.2147483640,M11.2147483648.0
EST5EDT,24855,J24856
EST5EDT,24856,J24857
EST5EDT,J2147483648,4294967290
EST5EDT,99999999999,J99999999999
EST5EDT,M3.2.0/596524,M11.1.0/99999999:99999999:99999999
EST596523:14:8EDT,M3.2.0,M11.1.0
EST-596524EDT99999999,M3.2.0,M11.1.0
EST1000000000000000000000000000
EST5EDT1000000000000000000000000000,M3.2.0,M11.1.0
EST1000000000000000000000000000EDT5,M3.2.0,M11.1.0
AEST-10AEDT,M10.1.0,M4.1.0/3
NZST-12NZDT,M9.5.0,M4.1.0/3
IST-1GMT0,M10.5.0,M3.5.0/1
<-03>3<-02>,M3.5.0/-2,M10.5.0/-1
CET-1CEST,M3.5.0,M10.5.0/3
CET-1CEST-3,M3.5.0,M10.5.0/3
A1B2C3
1
-9
+9
,
abc,def
EST 5
EST5 EDT
""".split("\n")[:-1]


def values(work):
    rng = random.Random(1)
    out = list(RULES)
    out += [f"./files/{p.name}" for p in sorted((work / "files").iterdir())]
    out += ["x" * n for n in (255, 256, 300, 4000)] + ["/" + "x" * n for n in (200, 4000)]
    pieces = ["EST", "CET", "<+01>", "<-1>", "AB", "5", "-3", "+4:30", "-1:", ":", ",", "M3.2.0", "M10.5.0", "/2", "/-1",
              "J60", "300", "/", "/25:30:10", "EDT", " ", ".", "M3", "é"]
    out += ["".join(rng.choices(pieces, k=rng.randrange(1, 9))) for _ in range(600)]
    names = [str(p.relative_to(ZONEINFO)) for p in sorted(ZONEINFO.rglob("*"))
             if p.is_file() and p.open("rb").read(4) == b"TZif" and not p.relative_to(ZONEINFO).parts[0] in ("posix", "right")]
    out += names + [f"/usr/share/zoneinfo/right/{n}" for n in names[::10] if (ZONEINFO / "right" / n).exists()]
    return out


def zone_files(directory):
    """Files that differ from valid ones in a way the reader handles."""
    directory.mkdir()
    good = (ZONEINFO / "America/New_York").read_bytes()
    second = good.index(b"TZif", 1)
    (directory / "empty").write_bytes(b"")
    (directory / "text").write_bytes(b"not a zone file\n" * 8)
    (directory / "magic").write_bytes(b"TZif")
    (directory / "good").write_bytes(good)
    (directory / "version1").write_bytes(good[:4] + b"\0" + good[5:])
    (directory / "version3").write_bytes(good[:4] + b"3" + good[5:second + 4] + b"3" + good[second + 5:])
    (directory / "no-footer").write_bytes(good[:good.rindex(b"\n", 0, -1)] + b"\n\n")
    (directory / "other-footer").write_bytes(good[:good.rindex(b"\n", 0, -1)] + b"\nXST5XDT,M3.2.0,M11.1.0\n")
    (directory / "tail").write_bytes(good + b"more")
    # Larger than 16 MiB: something behind the rule, and very many changes.
    (directory / "long").write_bytes(good + bytes(17 << 20))
    (directory / "long-rule").write_bytes(good[:-1] + b" " * (17 << 20) + b"\n")
    n = 2_000_000
    changes = b"".join(struct.pack(">q", -2_000_000_000 + 2000 * i) for i in range(n))
    many = (b"TZif2" + bytes(15) + struct.pack(">6l", 0, 0, 0, n, 2, 8) + changes + bytes(i % 2 for i in range(n))
            + struct.pack(">lBB", 3600, 0, 0) + struct.pack(">lBB", 7200, 1, 4) + b"ONE\0TWO\0")
    first = b"TZif2" + bytes(15) + struct.pack(">6l", 0, 0, 0, 0, 1, 1) + bytes(7)
    (directory / "many").write_bytes(first + many)
    (directory / "many-rule").write_bytes(first + many + b"\nONE-1TWO,M3.5.0,M10.5.0\n")


def archive(lib):
    return next(p for p in (lib / "libc.a", lib / "libvelc.a") if p.exists())


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="directory with libc.a or libvelc.a, and crt1.o")
    p.add_argument("--out", type=pathlib.Path)
    a = p.parse_args()
    if platform.machine() not in ("aarch64", "x86_64"):
        raise SystemExit("native aarch64 or x86_64 required")
    with tempfile.TemporaryDirectory(prefix="velc-zones-") as work:
        work = pathlib.Path(work)
        zone_files(work / "files")
        (work / "zone").write_bytes((ZONEINFO / "Asia/Tokyo").read_bytes())
        lines = values(work)
        for side, lib in (("musl", a.musl / "lib"), ("velc", a.velc)):
            subprocess.run(["gcc", "-O1", "-w", "-fno-builtin", "-nostdinc", "-isystem", a.musl / "include", "-static",
                            "-no-pie", "-nostdlib", "-o", work / side, lib / "crt1.o", HERE / "zones.c",
                            *([lib / "crti.o", lib / "crtn.o"] if side == "musl" else []),
                            "-Wl,--start-group", archive(lib), "-lgcc", "-Wl,--end-group"], check=True)
        # Independent runs over parts of the list, at the same time.
        size = len(lines) // 8 + 1
        parts = [lines[i:i + size] for i in range(0, len(lines), size)]
        jobs = {}
        for n, part in enumerate(parts):
            (work / f"in{n}").write_text("\n".join(part) + "\n")
        for n, side in itertools.product(range(len(parts)), ("musl", "velc")):
            jobs[n, side] = subprocess.Popen([work / side], stdin=open(work / f"in{n}"), cwd=work,
                                             stdout=open(work / f"{side}{n}", "wb"))
        codes = {k: j.wait(300) for k, j in jobs.items()}
        blocks = {}
        for side in ("musl", "velc"):
            blocks[side] = [b for n in range(len(parts)) for b in
                            (work / f"{side}{n}").read_bytes().decode(errors="backslashreplace").split("TZ=")[1:]]
        musl_ok = all(codes[n, "musl"] == 0 for n in range(len(parts)))
    if not musl_ok or len(blocks["musl"]) != len(lines):
        raise SystemExit(f"musl run incomplete: {codes}")
    differ = []
    for line, left, right in itertools.zip_longest(lines, blocks["musl"], blocks["velc"], fillvalue=""):
        if left != right:
            delta = [d for d in difflib.unified_diff(left.splitlines(), right.splitlines(), lineterm="", n=0)
                     if d[0] in "+-" and d[:3] not in ("---", "+++")]
            differ.append({"tz": line, "delta": delta})
    for row in differ[:40]:
        print(f"TZ={row['tz'][:70]!r}: {len(row['delta'])} lines")
        for text in row["delta"][:4]:
            print("   ", text[:170])
    print(f"{len(lines) - len(differ)}/{len(lines)} values same")
    if a.out:
        a.out.write_text(json.dumps({"values": len(lines), "different": differ}, indent=1) + "\n")
    return bool(differ or any(codes.values()))


if __name__ == "__main__":
    raise SystemExit(main())
