#!/usr/bin/env python3
"""Native, static file-backed size survey; leaves the archive size gate alone."""
import argparse
from collections import Counter
import itertools
import os
from pathlib import Path
import re
import subprocess
import tempfile

ROOTS = {
    "atan2": ('atan2', 'return atan2(1, 1) <= 0;'),
    "bsearch": ('bsearch', 'int a[] = {1, 2}; return bsearch(a, a, 2, sizeof *a, cmp) != a;'),
    "clock_gettime": ('clock_gettime', 'struct timespec t; return clock_gettime(CLOCK_MONOTONIC, &t) != 0;'),
    "empty": ('_start', 'return 0;'),
    "erf": ('erf', 'return erf(1) <= 0;'),
    "exp": ('exp', 'return exp(1) <= 1;'),
    "fenv": ('fegetround', 'return fegetround() != FE_TONEAREST;'),
    "fopen/fgets": ('fgets', 'char b[16]; FILE *f = fopen("input", "r"); '
                   'return !f || !fgets(b, sizeof b, f) || b[0] != \'2\' || fclose(f);'),
    "fopen/fputs": ('fputs', 'FILE *f = fopen("output", "w"); return !f || fputs("ok", f) < 0 || fclose(f);'),
    "fscanf": ('fscanf', 'int n; long double x; return fscanf(stdin, argc > 1 ? argv[1] : "%d %Lf", &n, &x) != 2 || n != 2;'),
    "getaddrinfo": ('getaddrinfo', 'struct addrinfo h = { .ai_flags = AI_NUMERICHOST }, *r; '
                   'if (getaddrinfo("127.0.0.1", 0, &h, &r)) return 1; freeaddrinfo(r);'),
    "getenv": ('getenv', 'const char *s = getenv("TZ"); return !s || s[0] != \'U\';'),
    "hello": ('puts', 'return puts("hello") < 0;'),
    "hypot": ('hypot', 'return hypot(3, 4) != 5;'),
    "iconv": ('iconv', 'iconv_t cd = iconv_open("UTF-8", "ISO-8859-1"); if (cd == (iconv_t)-1) return 1; '
              'char a[] = "a", b[8], *i = a, *o = b; size_t il = 1, ol = sizeof b; '
              'return iconv(cd, &i, &il, &o, &ol) != 0 || b[0] != \'a\' || iconv_close(cd);'),
    "inet_pton": ('inet_pton', 'struct in_addr a; return inet_pton(AF_INET, "127.0.0.1", &a) != 1;'),
    "jn": ('jn', 'return jn(2, 1) <= 0;'),
    "locale": ('setlocale', 'return !setlocale(LC_ALL, "C");'),
    "localtime": ('localtime', 'time_t t = 0; const struct tm *v = localtime(&t); return !v || v->tm_year != 70;'),
    "log": ('log', 'return log(2) <= 0;'),
    "malloc/free": ('malloc', 'void *p = malloc(7); if (!p) return 1; free(p);'),
    "mbrtowc": ('mbrtowc', 'wchar_t w; mbstate_t s = {0}; return mbrtowc(&w, "a", 1, &s) != 1 || w != L\'a\';'),
    "memcpy": ('memcpy', 'char a[2]; return memcpy(a, "a", sizeof a) != a || a[0] != \'a\';'),
    "posix_memalign": ('posix_memalign', 'void *p; if (posix_memalign(&p, 64, 9)) return 1; free(p);'),
    "pow": ('pow', 'return pow(2, 3) != 8;'),
    "printf": ('printf', 'return printf(argc > 1 ? argv[1] : "%d %.1f", 2, 1.5) != 5;'),
    "pthread_create/join": ('pthread_create', 'pthread_t t; void *out; return pthread_create(&t, 0, identity, argv) '
                            '|| pthread_join(t, &out) || out != argv;'),
    "pthread_mutex": ('pthread_mutex_lock', 'pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER; '
                      'return pthread_mutex_lock(&m) || pthread_mutex_unlock(&m);'),
    "qsort": ('qsort', 'int a[] = {2, 1}; qsort(a, 2, sizeof *a, cmp); return a[0] != 1;'),
    "realloc": ('realloc', 'void *p = malloc(7); if (!p) return 1; void *q = realloc(p, 97); '
                'if (!q) { free(p); return 1; } free(q);'),
    "regex": ('regcomp', 'regex_t r; if (regcomp(&r, "^[[:alpha:]]+$", REG_EXTENDED)) return 1; '
              'int s = regexec(&r, "abc", 0, 0, 0); regfree(&r); return s != 0;'),
    "sin": ('sin', 'return sin(1) <= 0;'),
    "snprintf": ('snprintf', 'char b[16]; return snprintf(b, sizeof b, argc > 1 ? argv[1] : "%d %.1f", 2, 1.5) != 5;'),
    "sqrt": ('sqrt', 'return sqrt(4) != 2;'),
    "sscanf": ('sscanf', 'int n; long double x; return sscanf("2 1.5", argc > 1 ? argv[1] : "%d %Lf", &n, &x) != 2 || n != 2;'),
    "strftime": ('strftime', 'struct tm t = { .tm_year = 70, .tm_mon = 0, .tm_mday = 1 }; '
                 'char b[16]; return strftime(b, sizeof b, "%F", &t) != 10 || b[0] != \'1\';'),
    "strstr": ('strstr', 'return !strstr("abcd", "bc");'),
    "strtod": ('strtod', 'return strtod("1.5", 0) != 1.5;'),
    "strtol": ('strtol', 'return strtol("123", 0, 10) != 123;'),
    "strtold": ('strtold', 'volatile long double x = strtold("1.5", 0); (void)x;'),
    "tanl": ('tanl', 'volatile long double x = tanl(1); (void)x;'),
    "tgamma": ('tgamma', 'return tgamma(3) != 2;'),
    "time": ('time', 'return time(0) <= 0;'),
    "wcstod": ('wcstod', 'return wcstod(L" 1.5", 0) != 1.5;'),
}


def run(*args, **kwargs):
    p = subprocess.run(args, capture_output=True, text=True, timeout=60, **kwargs)
    if p.returncode:
        raise SystemExit(f"{args[0]} exited {p.returncode}: {p.stderr[-3000:]}")
    return p


# Wide readelf section columns: name, type, VA, file offset, size, ES, flags.
SECTION = re.compile(r'^\s*\[\s*\d+\]\s+(\S+)\s+(\S+)\s+([0-9a-f]+)\s+[0-9a-f]+\s+'
                     r'([0-9a-f]+)\s+[0-9a-f]+\s+([A-Za-z]*)\s+\d+\s+\d+\s+\d+\s*$')
BUCKETS = ("text", "ro", "data", "bss", "unwind")
UNWIND = (".eh_frame", ".gcc_except_table", ".ARM.exidx", ".ARM.extab")
# GNU ld uses either one line or a section name followed by this continuation.
INPUT = re.compile(r'^\s+(\S+\s+)?0x([0-9a-f]+)\s+0x([0-9a-f]+)(?:\s+(.+?))?\s*$')


def sections(exe):
    for line in run("readelf", "-SW", exe).stdout.splitlines():
        if (row := SECTION.match(line)) and "A" in row[5]:
            name, kind, address, length, flags = row.groups()
            bucket = ("bss" if kind == "NOBITS" else "unwind" if name.startswith(UNWIND)
                      else "text" if "X" in flags else "data" if "W" in flags else "ro")
            yield int(address, 16), int(length, 16), bucket


def size(allocated):
    totals = Counter()
    for _, length, bucket in allocated:
        totals[bucket] += length
    if not totals["text"]:
        raise SystemExit("no allocated executable sections")
    return totals["text"], totals["ro"] + totals["unwind"], totals["data"], totals["bss"], totals["unwind"]


def containing(ranges, at, n):
    return next((value for start, length, value in ranges if start <= at and at + n <= start + length), None)


def map_inputs(text, allocated):
    for line in text.splitlines():
        if not (row := INPUT.fullmatch(line)):
            continue
        prefix, address, length, source = row.groups()
        at, n = int(address, 16), int(length, 16)
        bucket = containing(allocated, at, n) if n else None
        if bucket is None:
            continue
        if prefix and prefix.strip() == "*fill*":
            member = "[linker fill]"
        elif source and (archive := re.search(r'\.a\(([^()]+)\)$', source)):
            member = archive[1]
        elif source and source.endswith(".o"):
            member = Path(source).name
        elif source == "linker stubs":
            member = "[linker stubs]"
        else:
            continue
        yield at, n, bucket, member


def attribution(root, layout, provider, maptext, exe, allocated):
    def emit(kind, *fields):
        print(kind, os.uname().machine, root, layout, provider, *fields, sep="\t")

    spans = list(map_inputs(maptext, allocated))
    grouped = Counter()
    for _, n, bucket, member in spans:
        grouped[bucket, member] += n
    if not any(bucket == "text" and member not in {"main.o", "crt1.o"} for bucket, member in grouped):
        raise SystemExit(f"{root}: no code members in link map")
    for (bucket, member), n in sorted(grouped.items()):
        emit("input", bucket, n, member)
    for bucket in BUCKETS:
        actual = sum(n for _, n, kind in allocated if kind == bucket)
        accounted = sum(n for (kind, _), n in grouped.items() if kind == bucket)
        emit("residual", bucket, actual - accounted)

    # Several aliases can designate the same range. Report it once.
    symbols = {}
    for line in run("nm", "-S", "--defined-only", "--demangle=auto", exe).stdout.splitlines():
        fields = line.split(maxsplit=3)
        if len(fields) != 4 or not all(re.fullmatch(r'[0-9a-fA-F]+', s) for s in fields[:2]):
            continue
        address, length, _, name = fields
        at, n = int(address, 16), int(length, 16)
        bucket = containing(allocated, at, n) if n else None
        if bucket not in ("text", "ro", "data"):
            continue
        key = at, n, bucket
        symbols.setdefault(key, set()).add(name)
    members = [(at, n, member) for at, n, _, member in spans]
    for (at, n, bucket), aliases in sorted(symbols.items()):
        names = " | ".join(sorted(aliases))
        emit("symbol", bucket, n, containing(members, at, n) or "[no map member]", names)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("musl", type=Path, help="prefix with the pinned musl headers and library")
    ap.add_argument("velc", type=Path, help="directory with crt1.o and the static archive")
    ap.add_argument("roots", nargs="*", metavar="ROOT")
    ap.add_argument("--attribution", action="store_true", help="also print sized ELF symbols and mapped inputs")
    args = ap.parse_args()
    musl, velc = args.musl.resolve(), args.velc.resolve()
    roots = args.roots or ROOTS
    if set(roots) - ROOTS.keys():
        ap.error(f"unknown roots: {sorted(set(roots) - ROOTS.keys())}")
    version = subprocess.run([musl / "lib/libc.so"], capture_output=True, text=True, timeout=10).stderr
    if "Version 1.2.6" not in version.splitlines():
        raise SystemExit(f"wrong musl version: {version!r}")
    if os.uname().sysname != "Linux" or os.uname().machine not in ("x86_64", "aarch64"):
        raise SystemExit("run on native x86-64 or AArch64 Linux")
    source = Path(__file__).resolve().with_suffix(".c")
    print("survey\tarch\troot\tlayout\tprovider\tfile\ttext\tro\tdata\tbss\tunwind", flush=True)
    with tempfile.TemporaryDirectory(prefix="velc-static-survey-") as tmp:
        work = Path(tmp)
        (work / "input").write_text("2 1.5\n")
        for root in roots:
            symbol, witness = ROOTS[root]
            obj = work / "main.o"
            run("gcc", "-std=c11", "-O2", "-fno-builtin", "-fno-pie", "-fno-stack-protector",
                "-fno-asynchronous-unwind-tables", "-nostdinc", "-isystem", musl / "include",
                "-Wall", "-Werror", f"-DROOT=WITNESS({witness})", "-c", source, "-o", obj)
            undefined = {line.split()[-1] for line in run("nm", "-u", obj).stdout.splitlines() if line.split()}
            symbol = next((s for s in sorted(undefined) if s in (symbol, f"__isoc99_{symbol}")), symbol)
            if symbol != "_start" and symbol not in undefined:
                raise SystemExit(f"{root}: caller does not reference {symbol}")
            outputs = []
            for (layout, flags), (provider, lib) in itertools.product(
                (("default", ()), ("alternate", ("-Wl,--sort-section=name,-Ttext=0x402020",))),
                (("musl", musl / "lib"), ("velc", velc)),
            ):
                archive = next((p for p in (lib / "libc.a", lib / "libvelc.a") if p.is_file()), None)
                if archive is None:
                    raise SystemExit(f"no static archive in {lib}")
                crt, exe, mapfile = lib / "crt1.o", work / "exe", work / "map"
                linked = run("gcc", "-static", "-no-pie", "-nostdlib", "-Wl,--build-id=none",
                             f"-Wl,-Map={mapfile},--trace-symbol={symbol}", *flags, "-o", exe, crt, obj,
                             "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group")
                maptext = mapfile.read_text()
                loaded = re.findall(r"^LOAD (.*(?:/libc|/libvelc)\.a)$", maptext, re.M)
                if set(loaded) != {str(archive)}:
                    raise SystemExit(f"{root} {provider}: wrong archives in link map: {loaded}")
                wanted = str(crt) if symbol == "_start" else str(archive) + "("
                if not any(wanted in line and line.endswith(f"definition of {symbol}")
                           for line in linked.stderr.splitlines()):
                    raise SystemExit(f"{root} {provider}: missing definition from {wanted}: {linked.stderr}")
                if re.search(r"^\s*INTERP\b", run("readelf", "-lW", exe).stdout, re.M):
                    raise SystemExit(f"{root} {provider}: not static")
                result = run(exe, input="2 1.5\n", cwd=work, env={"TZ": "UTC0", "LC_ALL": "C"})
                outputs.append((result.stdout, result.stderr))
                allocated = list(sections(exe))
                text, ro, data, bss, unwind = size(allocated)
                print("survey", os.uname().machine, root, layout, provider, text + ro + data,
                      text, ro, data, bss, unwind, sep="\t", flush=True)
                if args.attribution:
                    attribution(root, layout, provider, maptext, exe, allocated)
            if len(set(outputs)) != 1:
                raise SystemExit(f"{root}: output mismatch {outputs!r}")


if __name__ == "__main__":
    main()
