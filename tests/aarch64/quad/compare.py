#!/usr/bin/env python3
"""Count matching records of two paired runs, per function."""
import collections
import struct
import sys

SIZE = 112
MAGNITUDE = (1 << 127) - 1
INFINITY = 0x7fff << 112
# Functions whose recorded result is a float or a double.
NARROW = {"nexttoward", "nexttowardf", "strtof", "strtod", "wcstof", "wcstod"}


def show(raw):
    words = struct.unpack("<10Qqii12sI", raw)
    pair = lambda i: f"{words[i + 1]:016x}{words[i]:016x}"
    return (f"in {pair(0)} {pair(2)} {pair(4)} out {pair(6)} {pair(8)} "
            f"extra {words[10]} flags {words[11]:#x} errno {words[12]} mode {words[14]}")


def result_only(raw):
    return raw[48:88]


def nan_only(a, b):
    """The values differ, but only in the sign or payload of NaN results."""
    other = a[:48] + b[48:80] + a[80:]
    if other != b:
        return False
    if a[96:108].rstrip(b"\0").decode() in NARROW:
        return False
    for at in (48, 64):
        x, y = (int.from_bytes(r[at:at + 16], "little") for r in (a, b))
        if x != y and min(x & MAGNITUDE, y & MAGNITUDE) <= INFINITY:
            return False
    return True


def main():
    reference, candidate = (open(path, "rb").read() for path in sys.argv[1:3])
    limit = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    # musl rounds some results of these functions wrongly. They are listed but
    # judged by an exact check of the caller instead.
    inexact = sys.argv[4:]
    if len(reference) != len(candidate) or len(reference) % SIZE or not reference:
        raise SystemExit("record streams have different shapes")
    counts = collections.OrderedDict()
    for at in range(0, len(reference), SIZE):
        a, b = reference[at:at + SIZE], candidate[at:at + SIZE]
        name = a[96:108].rstrip(b"\0").decode()
        entry = counts.setdefault(name, [0, 0, 0, 0, []])
        if a == b:
            entry[0] += 1
            continue
        if a[:48] != b[:48] or a[96:] != b[96:]:
            raise SystemExit("record streams have different inputs")
        entry[3 if nan_only(a, b) else 1 if result_only(a) != result_only(b) else 2] += 1
        if len(entry[4]) < limit:
            entry[4].append((at // SIZE, a, b))
    total = [0, 0, 0, 0]
    for name, (same, value, status, nans, examples) in counts.items():
        total = [total[0] + same, total[1] + value, total[2] + status,
                 total[3] + nans]
        if value or status or nans:
            print(f"{name:12} match {same} value-different {value} "
                  f"flags-or-errno-different {status} nan-sign-or-payload-different {nans}")
            for index, a, b in examples:
                print(f"  #{index} musl {show(a)}\n  #{index} velc {show(b)}")
    clean = [n for n, c in counts.items() if not any(c[1:4])]
    print(f"all records match ({len(clean)}):",
          " ".join(f"{n}={counts[n][0]}" for n in clean))
    print(f"TOTAL match {total[0]} value-different {total[1]} "
          f"flags-or-errno-different {total[2]} "
          f"nan-sign-or-payload-different {total[3]}")
    return any(any(c[1:4]) for name, c in counts.items() if name not in inexact)


if __name__ == "__main__":
    sys.exit(main())
