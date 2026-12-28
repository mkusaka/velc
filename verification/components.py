"""One reviewed release-object inventory for build, proof attribution and evidence."""
import pathlib
import sys

sys.path.append(str(pathlib.Path(__file__).resolve().parents[1] / "tools"))
import crates  # noqa: E402

# Ordered archive members, not a filesystem glob. New modules require review.
STATIC = {
    "alloc": "allocator",
    "stdio": "stdio",
    "posix": "posix",
    "makeshim": "makeshim",
    "postimer": "postimer",
    "cpuclock": "cpuclock",
    "intparse": "intparse",
    "wintparse": "wintparse",
    "strtod": "strtod",
    "signal": "signal",
    "linux": "linux",
    "inotify": "inotify",
    "memadvice": "memadvice",
    "confquery": "confquery",
    "sync": "sync",
    "getopt": "getopt",
    "subopt": "subopt",
    "dirfd": "dirfd",
    "glob": "glob",
    "net": "net",
    "netdb": "netdb",
    "protocol": "protocol",
    "sigmask": "sigmask",
    "env": "env",
    "dup": "dup",
    "pie": "pie",
    "jump": "jump",
    "fsmeta": "fsmeta",
    "civil": "civil",
    "vector": "vector",
    "timezone": "timezone",
    "temp": "temp",
    "scan": "scan",
    "process": "process",
    "msg": "msg",
    "mb": "mb",
    "sigwait": "sigwait",
    "execpath": "execpath",
    "dl": "dl",
    "pattr": "pattr",
    "thread": "thread",
    "tsd": "tsd",
    "wait": "wait",
    "thread_sync_extra": "thread_sync_extra",
    "sem": "sem",
    "namedsem": "namedsem",
    "identity": "identity",
    "thread_meta": "thread_meta",
    "event": "event",
    "accounts": "accounts",
    "cat": "cat",
    "textdomain": "textdomain",
    "pleval": "pleval",
    "mo": "mo",
    "iconv": "iconv",
    "ipc": "ipc",
    "posixmq": "posixmq",
    "search": "search",
    "avl": "avl",
    "fsstat": "fsstat",
    "mntent": "mntent",
    "filexfer": "filexfer",
    "ftw": "ftw",
    "xattr": "xattr",
    "termios": "termios",
    "wctype": "wctype",
    "tmpfile": "tmpfile",
    "wmem": "wmem",
    "sqrt": "sqrt",
    "trig32": "trig32",
    "float32": "float32",
    "pow": "pow",
    "gamma80": "gamma80",
    "pow80": "pow80",
    "log": "log",
    "trig": "trig",
    "trig80": "trig80",
    "atan": "atan",
    "scale": "scale",
    "exp": "exp",
    "fma64": "fma64",
    "fma80": "fma80",
    "fmaf": "fmaf",
    "decomp80": "decomp80",
    "complex": "complex",
    "csqrt": "csqrt",
    "erf": "erf",
    "log80": "log80",
    "logb80": "logb80",
    "exp80": "exp80",
    "hypot80": "hypot80",
    "round80": "round80",
    "x87round": "x87round",
    "hyper": "hyper",
    "remquo": "remquo",
    "cpow": "cpow",
    "hyper80": "hyper80",
    "invhyper80": "invhyper80",
    "significand": "significand",
    "scalb": "scalb",
    "exp10": "exp10",
    "gamma": "gamma",
    "lgammar": "lgammar",
    "lgammal": "lgammal",
    "bessel0": "bessel0",
    "besseln": "besseln",
    "cexp": "cexp",
    "select80": "select80",
    "cbrt80": "cbrt80",
    "rem80": "rem80",
    "invhyper": "invhyper",
    "regex": "regex",
    "fmod": "fmod",
    "rng": "rng",
    "random": "random",
    "procfd": "procfd",
    "strftime": "strftime",
    "strptime": "strptime",
    "spawn": "spawn",
    "cryptmd5": "cryptmd5",
    "cryptsha256": "cryptsha256",
    "cryptsha512": "cryptsha512",
    "cancel": "cancel",
    "sysadmin": "sysadmin",
    "setxid": "setxid",
    "clone": "clone",
    "tmpname": "tmpname",
    "legacy": "legacy",
    "shadow": "shadow",
    "wordexp": "wordexp",
    "crypt": "crypt",
    "ifaddr": "ifaddr",
    "resolver": "resolver",
    "aio": "aio",
    "mqnotify": "mqnotify",
}
# The crates that the units import: tools/crates.py puts their objects beside those of the units, and the
# libraries have them as they have a unit.
CRATES = [crate.replace("-", "_") for crate in crates.graph()]
RELEASE = {
    "velc": ("verification.json", "verified.o", "normal.o", "velc.o"),
    "velc_runtime": ("runtime-verification.json", "runtime.o", "runtime-rustc.o", "runtime.o"),
    **{"velc_" + crate: (unit + "-verification.json", unit + ".o",
                         unit + "-rustc.o", unit + ".o")
       for crate, unit in STATIC.items()},
}
if there := set(CRATES) & set(RELEASE):
    raise ValueError(f"both a unit and a crate: {sorted(there)}")
RELEASE |= {name: (name + "-verification.json", name + ".o", name + "-rustc.o", name + ".o") for name in CRATES}
# The interpreter is a separate output. Never put its entry adapters or
# strong lookup overrides into the ET_EXEC/static PIE archive.
INTERPRETER={"velc_ldso": ("ldso-verification.json","ldso.o","ldso-rustc.o","ldso.o")}
PROFILE={**RELEASE,**INTERPRETER}
if len({fields[3] for fields in RELEASE.values()}) != len(RELEASE):
    raise ValueError("duplicate release member")

if __name__ == "__main__":
    if sys.argv[1:] == ["modules"]:
        print(*STATIC)
    elif sys.argv[1:] == ["members"]:
        print(*(fields[3] for fields in RELEASE.values()))
    elif sys.argv[1:] == ["units"]:
        print(*(fields[3].removesuffix(".o") for fields in RELEASE.values()))
    elif sys.argv[1:] == ["evidence"]:
        print(*dict.fromkeys(["crt1.o", "rcrt1.o", "libvelc.a", "libvelc-units.a", "libvelc.so", "Scrt1.o", "libc.so"] +
                              [f for terms in PROFILE.values() for f in terms]))
    else:
        raise SystemExit("expected modules, members, units or evidence")
