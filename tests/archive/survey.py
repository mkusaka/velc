#!/usr/bin/env python3
"""Native, static file-backed size survey; leaves the archive size gate alone."""
import argparse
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
SECTION = re.compile(r'^\s*\[\s*\d+\]\s+(\S+)\s+(\S+)\s+(?:[0-9a-f]+\s+){2}'
                     r'([0-9a-f]+)\s+[0-9a-f]+\s+([A-Z]*)\s+\d+\s+\d+\s+\d+\s*$')


def size(exe):
    totals = [0] * 5  # executable, read-only, initialized writable, NOBITS, unwind subset
    for line in run("readelf", "-SW", exe).stdout.splitlines():
        if not (row := SECTION.match(line)):
            continue
        name, kind, length, flags = row.groups()
        if "A" not in flags:
            continue
        n = int(length, 16)
        totals[3 if kind == "NOBITS" else 0 if "X" in flags else 2 if "W" in flags else 1] += n
        if kind != "NOBITS" and name.startswith((".eh_frame", ".gcc_except_table", ".ARM.exidx", ".ARM.extab")):
            totals[4] += n
    if not totals[0]:
        raise SystemExit(f"no allocated executable sections in {exe}")
    return totals


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("musl", type=Path, help="prefix with the pinned musl headers and library")
    ap.add_argument("velc", type=Path, help="directory with crt1.o and the static archive")
    ap.add_argument("roots", nargs="*", metavar="ROOT")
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
                loaded = re.findall(r"^LOAD (.*(?:/libc|/libvelc)\.a)$", mapfile.read_text(), re.M)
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
                text, ro, data, bss, unwind = size(exe)
                print("survey", os.uname().machine, root, layout, provider, text + ro + data,
                      text, ro, data, bss, unwind, sep="\t", flush=True)
            if len(set(outputs)) != 1:
                raise SystemExit(f"{root}: output mismatch {outputs!r}")


if __name__ == "__main__":
    main()
