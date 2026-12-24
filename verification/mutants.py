#!/usr/bin/env python3
"""Check that Verus rejects wrong versions of proven functions.

usage: mutants.py [--verus DIR] [--jobs N] [UNIT ...]

Each row names one executable expression in one function and a wrong
replacement. The whole crate is then verified as it is for a release. The row
passes only if the source compiles, Verus reports a failed proof inside the
mutated function and no object is written. A row whose text no longer occurs
exactly once in its function is an error, so the table cannot go stale
unnoticed. This shows that a contract constrains the code at that point; it is
not evidence for code that has no row.
"""
import argparse
import concurrent.futures as futures
import json
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
# unit, file in crates/velc-UNIT/src, function, correct text, wrong text
ROWS = [
    ("stdio", "output_bounds.rs", "build_mode", "ModePlan{access,", "ModePlan{access:access & WR,"),
    ("stdio", "output_bounds.rs", "build_mode", "0o2100i32", "0o100i32"),
    ("stdio", "buffer_math.rs", "write_step", "Some((true,first-sent,second))", "Some((true,first,second))"),
    ("stdio", "buffer_math.rs", "write_step", "second-(sent-first)", "second"),
    ("stdio", "seek_math.rs", "tell_origin", "pending!=0&&append{2}", "append{2}"),
    ("stdio", "seek_math.rs", "logical_position", "-unread as i64)", ")"),
    ("stdio", "seek_math.rs", "reopen_status", "flags & !(0o100i32 | 0o200i32 | 0o2000000i32);\n assert",
     "flags & !(0o100i32 | 0o200i32);\n assert"),
    ("stdio", "wide_streams.rs", "decoder_width", "Some(1)", "Some(code)"),
    ("stdio", "wide_streams.rs", "chunk_room", "Some(used+n)", "Some(used)"),
    ("stdio", "wide_streams.rs", "wide_line_last", "(n-1) as usize", "n as usize"),
    ("stdio", "lines_math.rs", "line_window", "room-i-1", "room-i"),
    ("stdio", "lines_math.rs", "line_admits", "room-i>1", "room-i>0"),
    ("stdio", "lines_math.rs", "delimiter_span", "(i+1,true)", "(i,true)"),
    ("stdio", "lines_math.rs", "delimiter_span", "(i+k+1,true)", "(i+k,true)"),
    ("stdio", "lines_math.rs", "equal_bytes", "\n    t\n}", "\n    t>>1\n}"),
    ("stdio", "lines_math.rs", "first_equal", "(n/8) as usize", "(n/8+1) as usize"),
    ("stdio", "output_bounds.rs", "io_count", "Some(size*count)\n    } else if", "Some(count)\n    } else if"),
    ("stdio", "output_bounds.rs", "digits_in", "start==24 || v!=0", "v!=0"),
    ("stdio", "buffer_math.rs", "pull", "(used,at+used)", "(used,at)"),
    ("stdio", "buffer_math.rs", "push_down", "n<=at-floor", "n<=at"),
    ("stdio", "buffer_math.rs", "read_split", "Some((n,got-front))", "Some((n,got-front-1))"),
    ("stdio", "buffer_math.rs", "buffer_plan", "{size-UNGET}", "{size}"),
    ("stdio", "buffer_math.rs", "choose_orientation", "old!=0||requested==0{old}", "requested==0{old}"),
    ("stdio", "memstream.rs", "position", "target>cap as i128", "target>=cap as i128"),
    ("stdio", "memstream.rs", "available", "pos>=end{0}else if end-pos<want{end-pos}else{want} }", "pos>=end{0}else{want} }"),
    ("stdio", "memstream.rs", "storage", "end+1", "end"),
    ("stdio", "wide_scan.rs", "set_contains", "||c==hi", ""),
    ("stdio", "wide_scan.rs", "text_extent", "Some(n*4)", "Some(n*2)"),
    ("stdio", "wide_scan.rs", "text_low", "used>cap-4", "used>=cap-4"),
    ("strtod", "limbs.rs", "divide_step", "(limb/power+carry,", "(limb/power,"),
    ("strtod", "limbs.rs", "double_step", "+carry as u64;", ";"),
    ("strtod", "limbs.rs", "double_step", "if v>1000000000{", "if v>1000000001{"),
    ("strtod", "limbs.rs", "halve_step", "(1u32<<s)-1", "(1u32<<s)-2"),
    ("intparse", "scanner.rs", "digit_in", "as u64 + 10", "as u64"),
    ("intparse", "scanner.rs", "digit_in", "base <= 10 || d < 10", "d < 100"),
    ("intparse", "scanner.rs", "leading", "v = v * base + d;", "v = v * base;"),
    ("intparse", "scanner.rs", "leading", "return (i,v,true)", "return (i,v,false)"),
    ("scan", "lib.rs", "admits", "count<width}", "count<=width}"),
    ("scan", "lib.rs", "width_digit", "x as usize}", "(x+1) as usize}"),
    ("scan", "lib.rs", "modifier", "(Size::Byte,2)", "(Size::Byte,1)"),
    ("scan", "lib.rs", "signed", "u64::MAX-self.value+1", "u64::MAX-self.value"),
    ("scan", "lib.rs", "fail", "input&&count==0 {-1}", "input {-1}"),
    ("scan", "lib.rs", "decode_outcome", "code==usize::MAX-1{1}", "code==usize::MAX-2{1}"),
    ("scan", "lib.rs", "alloc_extend", "Some(2*cap+1)", "Some(2*cap)"),
    ("scan", "lib.rs", "alloc_extent", "Some(n*4)", "Some(n*2)"),
    ("scan", "text.rs", "name", "self.put(high,on);", ""),
    ("scan", "text.rs", "parse", "self.inside=[invert;256];", "self.inside=[false;256];"),
    ("scan", "real.rs", "keep_digit", "used<cap{Some", "used<=cap{Some"),
    ("scan", "real.rs", "scale", "exponent as i128+shift*unit", "exponent as i128+shift"),
    ("scan", "real.rs", "scale_text", "48+(v%10) as u8", "48+(a%10) as u8"),
    ("stdio", "float80_decimal.rs", "seed_limb", "scaled % SEED_UNIT", "fraction % SEED_UNIT"),
    ("stdio", "float80_decimal.rs", "shifted_limb", "+c as u64", ""),
    ("stdio", "float80_decimal.rs", "halved_limb", "(limb >> sh) + carry", "(limb >> sh)"),
    ("stdio", "float80_decimal.rs", "kept_limbs", "/ 9 }", "/ 10 }"),
    ("stdio", "float80_decimal.rs", "round_place", "3 => 1_000_000", "3 => 10_000_000"),
    ("stdio", "float80_decimal.rs", "residue", "rest == half { 5 }", "rest == half { 6 }"),
    ("stdio", "float80_decimal.rs", "decimal_carry", "kept+step", "value+step"),
    ("stdio", "float80_decimal.rs", "limb_text", "(48 + d / 10)", "(48 + d % 10)"),
    ("stdio", "float80_decimal.rs", "decimal_cut", "{p+exp+1}", "{p+exp}"),
    ("stdio", "float80_decimal.rs", "decimal_notation", "{ form==b'e'||form==b'g'&&(exp< -4||p<=exp) }",
     "{ form==b'e'||form==b'g'&&(exp< -5||p<=exp) }"),
    ("netdb", "hostent.rs", "forward_width", "{ 16 }", "{ 4 }"),
    ("netdb", "hostent.rs", "translate", "_=>(74,3)", "_=>(0,1)"),
    ("netdb", "hostent.rs", "layout", "after+name+1+8+w", "after+name+8+w"),
    ("netdb", "hostent.rs", "numeric_name_end", "return Some(at);", "return Some(at - 1);"),
    ("netdb", "hostent.rs", "reverse_name_fits", "bytes < cap - name", "bytes <= cap - name"),
    ("netdb", "service.rs", "space", "b>=9", "b>=10"),
    ("netdb", "service.rs", "fits", "bytes<avail", "bytes<=avail"),
    ("netdb", "service.rs", "swap", "lo*256+hi", "hi*256+lo"),
    ("netdb", "service.rs", "at_token", "if at!=0 {", "if at>1 {"),
    ("netdb", "service.rs", "open_name_errno", "r==13 {2}", "r==14 {2}"),
    ("rt", "startup_checks.rs", None, "c:(flags | LARGEFILE) as usize,d:mode as usize",
     "c:(flags | LARGEFILE) as usize,d:0"),
    ("regex", "bounds.rs", "char_advance", "Some(p + w as usize)", "Some(p + 1)"),
    ("regex", "bounds.rs", "regex_range", "a <= x && x <= b", "a < x && x <= b"),
    ("regex", "bounds.rs", "gap", "(None, max + 1)", "(None, next)"),
    ("regex", "bounds.rs", "take_result_len", "{ n - 1 }", "{ n }"),
    ("regex", "bounds.rs", "child", "Some(2 * i + 1)", "Some(2 * i + 2)"),
    ("regex", "bounds.rs", "accum", "n <= 255", "n <= 256"),
    ("timezone", "standalone.rs", "year_of", "month_start(y,1)*86400>t\n", "month_start(y,1)*86400>t+1\n"),
    ("timezone", "standalone.rs", "year_of", "month_start(y+1,1)*86400<=t", "month_start(y+1,1)*86400<t"),
    ("float32", "standalone.rs", "log_usual", " && x!=0x3f800000", ""),
    ("float32", "standalone.rs", "exp_usual", "<0x42b00000", "<=0x42b00000"),
    ("exp", "standalone.rs", "exp2_usual", "<0x03f0_0000_0000_0000", "<0x0400_0000_0000_0001"),
    ("tsd", "standalone.rs", "current", "owner != 0 && ", ""),
    ("posix", "vdso.rs", "get", "image.size - at < n", "image.size - at + 1 < n"),
    ("posix", "vdso.rs", "same", "image.size - at <= text.len()", "image.size - at < text.len()"),
    ("posix", "vdso.rs", "find", "offset != 0 || size > usize::MAX - base", "offset != 0"),
]
# Code that only exists on AArch64. The unit core is crates/velc-ffi, and its
# file names start with the crate of the module.
MEM, STRING = "velc-mem/src/", "velc-string/src/"
AARCH64_ROWS = [
    ("core", MEM + "compare.rs", "compare_ends", "let p = c.n - w;", "let p = c.n - w + 1;"),
    ("core", MEM + "compare.rs", "compare_ends", "return difference(c, p + i);", "return difference(c, i);"),
    ("core", MEM + "compare.rs", "compare_short", "c.n >= 8 { return compare_ends(c, 8)",
     "c.n >= 8 { return compare_ends(c, 4)"),
    ("core", MEM + "compare.rs", "skip_absent/2", "p += 16;", "p += 32;"),
    ("core", MEM + "compare.rs", "skip_absent/2", "if r < 16 { return p + r; }", ""),
    ("core", MEM + "compare.rs", "skip_absent_back/2", "return i; }", "return i - 16; }"),
    ("core", MEM + "transfer.rs", "small", "n <= 64 { pair(c, 0, n, 32)", "n <= 65 { pair(c, 0, n, 32)"),
    ("core", MEM + "transfer.rs", "small", "n >= 4 { pair(c, 0, n, 4)", "n >= 3 { pair(c, 0, n, 4)"),
    ("core", MEM + "fill.rs", "small", "n >= 8 { pair(c, 0, n, 8, b)", "n >= 8 { pair(c, 0, n, 4, b)"),
    ("core", STRING + "verified_scan.rs", "skip_quiet/2", "i += 16;", "i += 17;"),
    ("core", STRING + "verified_scan.rs", "skip_quiet/2", "if first < whole { return from + first; }", ""),
    ("core", STRING + "verified_scan.rs", "skip_equal/2", "if p != q || p == 0 { return i; }", "if p == 0 { return i; }"),
    ("core", STRING + "verified_scan.rs", "skip_equal/2", "% 4096 <= 4080 && (b as", "% 4096 <= 4081 && (b as"),
    ("core", STRING + "verified_scan.rs", "find_last/1", "let mut i = end + 1;", "let mut i = end;"),
    ("core", STRING + "verified_scan.rs", "record/1", "let word = self.words[i] | (1u64 << shift);",
     "let word = 1u64 << shift;"),
    ("core", STRING + "verified_scan.rs", "skip_set/2", "accept || count != 1", "accept || count == 0"),
    ("core", STRING + "verified_copy.rs", "skip_copy/2", "put16(dst, s, i, 16, Ghost(input))",
     "put16(dst, s, i, 15, Ghost(input))"),
    ("core", STRING + "verified_copy.rs", "skip_copy/2", "if b == 0 { return i; }", ""),
    ("core", STRING + "verified_find.rs", "skip_starts/2", "m-1,first,last,Ghost(hraw)", "m-1,first,first,Ghost(hraw)"),
    ("core", STRING + "verified_find.rs", "skip_starts/2", "end-at-m<15 { return (at,seen); }\n        }",
     "end-at-m<13 { return (at,seen); }\n        }"),
    ("core", STRING + "verified_find.rs", "first_start/2", "        r\n    }", "        r+1\n    }"),
    ("core", STRING + "wide.rs", "skip_words/2", "i+=4;", "i+=5;"),
    ("core", STRING + "wide.rs", "skip_move/2", "while len-i>=4", "while len-i>=3"),
    ("quad", "exact.rs", "shift_jam", "m << (128 - n) != 0;", "m << (127 - n) != 0;"),
    ("quad", "exact.rs", "wide_mul", "a1 * b1 + (mid >> 64) + (mid2 >> 64)", "a1 * b1 + (mid2 >> 64)"),
    ("quad", "exact.rs", "round", "rest == half && kept & 1 != 0", "rest == half"),
    ("quad", "exact.rs", "round", "bits < infinity {", "bits <= infinity {"),
    ("quad", "exact.rs", "round", "let tiny = e < 1;", "let tiny = e < 0;"),
    ("quad", "exact.rs", "round", "else if tiny { UNDERFLOW | INEXACT }", "else if tiny { INEXACT }"),
    ("quad", "exact.rs", "divide", "quotient = 1;", "quotient = 0;"),
    ("quad", "exact.rs", "divide", "digit += 1;", "digit += 2;"),
    ("mb", "lib.rs", "two", "(a-192) as u32*64", "(a-192) as u32*32"),
    ("mb", "lib.rs", "three", "v<0xd800||v>0xdfff", "v<0xd800||v>0xdffe"),
    ("mb", "lib.rs", "three", "v>=0x800&&", ""),
]
if platform.machine() in ("aarch64", "arm64"):
    ROWS += AARCH64_ROWS
REJECTED = re.compile(r"^error: (postcondition|precondition|invariant|assertion|loop invariant|possible|"
                      r"unable to prove|decreases)[^\n]*\n\s*--> ([^\n:]+):(\d+):", re.M)


def body(text, name):
    """Offsets of a function, from its header to the next one at the same depth.

    NAME/1 and NAME/2 choose between two functions with that name, one per target.
    """
    if name is None:
        return 0, len(text)
    name, _, place = name.partition("/")
    heads = list(re.finditer(rf"^[^\n/]*\bfn {re.escape(name)}\b", text, re.M))
    if len(heads) != (2 if place else 1):
        raise ValueError(f"{len(heads)} functions named {name}")
    start = heads[int(place or 1) - 1].start()
    depth, opened = 0, False
    for m in re.finditer(r"[{}]", text[start:]):
        depth += 1 if m.group() == "{" else -1
        # A contract may contain blocks of its own, so the function only ends
        # at a closing brace in the first column or on the last line of it.
        opened = opened or depth > 0
        end = start + m.end()
        rest = text[end:]
        if opened and depth == 0 and re.match(r"[ \t]*\n(\s*\n)*\s*(#\[|//|pub|fn|spec|proof|const|\}|$)", rest):
            return start, end
    raise ValueError(f"no end of {name}")


def check(row, command):
    unit, file, name, right, wrong = row
    label = f"{unit}/{file} {name or 'file'}: {right!r} -> {wrong!r}".replace("\n", " ")
    with tempfile.TemporaryDirectory(prefix="mutant-") as scratch:
        tree = pathlib.Path(scratch) / "crates"
        shutil.copytree(ROOT / "crates", tree)
        core = unit == "core"
        path = tree / (file if core else f"velc-{unit}/src/{file}")
        root = tree / ("velc-ffi/src/lib.rs" if core else f"velc-{unit}/src/standalone.rs")
        text = path.read_text()
        try:
            start, end = body(text, name)
        except ValueError as error:
            return label, f"stale row: {error}"
        if text[start:end].count(right) != 1:
            return label, f"stale row: text occurs {text[start:end].count(right)} times"
        at = text.index(right, start)
        path.write_text(text[:at] + wrong + text[at + len(right):])
        first, last = text.count("\n", 0, start) + 1, text.count("\n", 0, end) + 1
        target = pathlib.Path(scratch) / "mutant.o"
        crate = {"rt": "velc_runtime", "core": "velc"}.get(unit, f"velc_{unit}")
        run = subprocess.run(
            [*command, "--output-json", "--compile", "--crate-name", crate, "--crate-type", "lib",
             "--edition", "2021" if core else "2024", "-Cpanic=abort", "-Copt-level=3", "-Crelocation-model=pic",
             "-Ccodegen-units=1", "--emit=obj", "-o", str(target), str(root)],
            text=True, capture_output=True, cwd=scratch)
        try:
            result = json.loads(run.stdout)["verification-results"]
        except (ValueError, KeyError):
            return label, "no verifier result: " + run.stderr[:300]
        if target.exists():
            return label, "an object was written"
        if run.returncode == 0 or result.get("success") or not result.get("errors"):
            return label, "accepted or not compiled: " + run.stderr[:300]
        places = [(pathlib.Path(p).name, int(n)) for _, p, n in REJECTED.findall(run.stderr)]
        if not any(p == path.name and (name is None or first <= n <= last) for p, n in places):
            return label, f"rejected elsewhere: {places or run.stderr[:300]}"
    return label, None


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--verus", help="directory of the verifier; default is verus on PATH")
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("units", nargs="*")
    args = cli.parse_args()
    command = [f"{args.verus}/verus"] if args.verus else ["verus"]
    rows = [r for r in ROWS if not args.units or r[0] in args.units]
    failed = 0
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        for label, problem in pool.map(lambda r: check(r, command), rows):
            if problem:
                failed += 1
                print(f"FAIL {label}\n     {problem}")
    print(f"{len(rows) - failed} of {len(rows)} wrong versions rejected in the changed function")
    return bool(failed) or not rows


if __name__ == "__main__":
    sys.exit(main())
