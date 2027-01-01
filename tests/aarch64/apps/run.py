#!/usr/bin/env python3
"""Run the test suites of real programs under musl and velc on AArch64.

Sources are pinned and unmodified. The unit of comparison is one line that a
suite prints for one of its tests, so the denominator is what musl prints. A
test that fails under both is counted apart and is not a pass.
"""
import argparse
import concurrent.futures as futures
import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
PINS = {
    "lua": ("git", "lua-5.4.7", "1ab3208a1fceb12fca8f24ba57d6e13c5bff15e3"),
    "busybox": ("git", "busybox-1.37.0", "be7d1b7b1701d225379bc1665487ed0871b592a5"),
    "make": ("file", "make.tgz", "dd16fb1d67bfab79a72f5e8390735c49e3e8e70b4945a15ab1f81ddb78658fb3"),
    "sqlite": ("file", "sq.zip", "1d3049dd0f830a025a53105fc79fd2ab9431aea99e137809d064d8ee8356b032"),
}
KERNEL = ("linux", "asm-generic", "mtd", "scsi", "sound", "drm", "rdma", "misc", "video", "xen")


def sh(command, cwd, env=None, limit=600):
    done = subprocess.run(["bash", "-c", command], cwd=cwd, env=env, text=True, errors="replace",
                          stdin=subprocess.DEVNULL, capture_output=True, timeout=limit)
    return done.returncode, done.stdout + done.stderr


def need(command, cwd, env=None):
    code, log = sh(command, cwd, env)
    if code:
        raise RuntimeError(f"{command[:100]}\n{log[-3000:]}")
    return log


def source(name, args, work):
    kind, path, pin = PINS[name]
    origin = args.sources / path
    if kind == "git":
        head = need("git rev-parse HEAD; git status --porcelain", origin).split()
        if head != [pin]:
            raise RuntimeError(f"{name}: not the pinned tree")
        shutil.copytree(origin, work / "src", ignore=shutil.ignore_patterns(".git"))
        return work / "src"
    if hashlib.sha256(origin.read_bytes()).hexdigest() != pin:
        raise RuntimeError(f"{name}: wrong archive")
    (work / "unpack").mkdir()
    need(f"{'tar xzf' if path.endswith('tgz') else 'unzip -q'} {origin}", work / "unpack")
    (top,) = (work / "unpack").iterdir()
    top.rename(work / "src")
    return work / "src"


# Each application's suite emits (test, result) rows. Context.compare runs it
# against both libraries in separate copies of the built tree.

def lua(ctx):
    src = ctx.source
    flags = "-O2 -std=gnu99 -DLUA_COMPAT_5_3 -DLUA_USE_POSIX" + (" -DLUA_USE_DLOPEN" if ctx.dynamic else "")
    need(f"$CC {flags} -Wl,-E -o lua onelua.c -lm", src, ctx.env)
    if ctx.dynamic:
        need("make -C testes/libs CC=\"$CC\" CWARNS= LUA_DIR=../../ CFLAGS='-O2 -I../../ -fPIC -shared'", src, ctx.env)
    # all.lua stops at the first failure, and musl itself fails two files, so
    # every file it names runs in its own interpreter. heavy.lua is not one of
    # them. main.lua needs readline's echo and fails under both libraries.
    files = sorted(set(re.findall(r"(?:dofile|report|loadfile)\s*\(?['\"](\w+\.lua)",
                                  (src / "testes/all.lua").read_text())))

    def run(tree):
        def one(file):
            here = tree / "testes" / f"run-{file}"
            shutil.copytree(src / "testes", here)
            # Without dlopen upstream offers _port for the C module tests.
            port = "_port=true" if file == "attrib.lua" and not ctx.dynamic else ""
            chunk = "'coroutine.wrap(assert(loadfile[[big.lua]]))()'" if file == "big.lua" else f"'{port}' {file}"
            code, log = sh(f"ulimit -s 8192; ../../lua -W -e {chunk} 2>&1", here, ctx.clean, 900)
            error = re.search(r"^\S*lua: (.*)$", log, re.M)
            text = error[1] if error else (log.strip().splitlines() or [""])[-1]
            text = re.sub(r"0x[0-9a-f]+|/tmp/lua_\w+|\d+\.\d+(e-?\d+)?", "#", text)
            return file, ("Error " if code else "") + f"exit {code}: {text}"
        with futures.ThreadPoolExecutor(ctx.args.jobs) as pool:
            return list(pool.map(one, files))
    return ctx.compare(run, "lua")


def make(ctx):
    need("./configure --disable-nls --without-guile --disable-dependency-tracking CC=\"$CC\" CFLAGS=-O2 "
         "--build=aarch64-unknown-linux-gnu --host=aarch64-linux-musl && make -j4 MAKEINFO=true", ctx.source, ctx.env)

    def run(tree):
        code, log = sh("cd tests && perl run_make_tests.pl -srcdir .. -make ../make 2>&1", tree, ctx.clean, 900)
        rows = re.findall(r"^(\S+/\S+) \.+ +(.*)$", log, re.M)
        return rows + [("exit", str(code)), ("tail", log[-300:] if not rows else "")]
    return ctx.compare(run, "make")


def busybox(ctx):
    src = ctx.source
    link = "CONFIG_STATIC=y" if not ctx.dynamic else "# CONFIG_STATIC is not set"
    # tc needs removed kernel headers, and this release's SHA acceleration
    # only compiles for x86. The sources stay unmodified.
    off = " ".join(f"-e 's/^CONFIG_{x}=y/# CONFIG_{x} is not set/'" for x in ("TC", "SHA1_HWACCEL", "SHA256_HWACCEL"))
    need(f"make defconfig HOSTCC=gcc >/dev/null && sed -i {off} "
         f"-e 's/^# CONFIG_STATIC is not set/{link}/' .config && (yes '' || true) | make oldconfig HOSTCC=gcc >/dev/null",
         src, ctx.clean)
    # The unstripped link product is the program; the driver links it twice.
    need("make -j4 HOSTCC=gcc CC=\"$CC\" SKIP_STRIP=y busybox_unstripped", src, ctx.env)

    def run(tree):
        shutil.copy2(tree / "busybox_unstripped", tree / "busybox")
        need("make HOSTCC=gcc busybox.links applets/usage_pod -s >/dev/null 2>&1; true", tree, ctx.clean)
        # start-stop-daemon -x looks for its program among all processes and does not start
        # it again, so a pwd of another suite fails this one: give each run its own processes.
        code, log = sh("cd testsuite && SKIP_KNOWN_BUGS=1 unshare -Upf --map-current-user --mount-proc ./runtest 2>&1", tree, ctx.clean, 900)
        rows = re.findall(r"^(?:PASS|FAIL|SKIPPED|UNTESTED): .*$", log, re.M)
        if not rows:
            raise RuntimeError(f"busybox: no test ran, exit {code}\n{log[-3000:]}")
        return [(r.split(": ", 1)[1], r.split(":")[0]) for r in rows] + [("exit", str(code))]
    return ctx.compare(run, "busybox_unstripped")


def sqlite(ctx):
    options = " ".join("-DSQLITE_" + x for x in (
        "THREADSAFE=1", "ENABLE_FTS5", "ENABLE_RTREE", "ENABLE_MATH_FUNCTIONS", "ENABLE_DBSTAT_VTAB",
        "ENABLE_STMTVTAB", "ENABLE_COLUMN_METADATA", "ENABLE_GEOPOLY", "DEFAULT_WORKER_THREADS=3",
        *(() if ctx.dynamic else ("OMIT_LOAD_EXTENSION",))))
    need(f"$CC -O2 {options} -o sqlite3 shell.c sqlite3.c -ldl -lm -lpthread", ctx.source, ctx.env)

    def run(tree):
        rows = []
        for script in sorted((HERE / "sql").glob("*.sql")):
            code, log = sh(f"./sqlite3 -batch {script.stem}.db < {script} 2>&1", tree, ctx.clean, 300)
            rows += [(f"{script.stem}:{i}", line) for i, line in enumerate(log.splitlines())]
            rows.append((script.stem + " exit", str(code)))
            _, log = sh(f"./sqlite3 -batch {script.stem}.db 'pragma integrity_check' .dump | sha256sum", tree, ctx.clean)
            rows.append((script.stem + " dump", log.strip()))
        return rows
    return ctx.compare(run, "sqlite3")


class Context:
    def __init__(self, name, mode, args):
        self.name, self.mode, self.args = name, mode, args
        self.dynamic = mode == "dynamic"
        self.work = args.out / f"{name}-{mode}"
        if self.work.exists():
            shutil.rmtree(self.work)
        self.work.mkdir(parents=True)
        kernel = self.work / "kernel"
        kernel.mkdir()
        for d in KERNEL:
            if pathlib.Path("/usr/include", d).exists():
                (kernel / d).symlink_to(f"/usr/include/{d}")
        (kernel / "asm").symlink_to("/usr/include/aarch64-linux-gnu/asm")
        self.interpreter = self.work / "interpreter"
        self.clean = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "HOME": str(self.work), "TZ": "UTC"}
        self.env = {**self.clean, "CC": str(HERE / "cc.sh"), "APP_MODE": mode, "APP_MUSL": str(args.musl),
                    "APP_VELC": str(args.velc), "APP_KERNEL": str(kernel), "APP_INTERPRETER": str(self.interpreter)}
        self.select("musl")
        self.source = source(name, args, self.work)

    def select(self, side):
        self.interpreter.unlink(missing_ok=True)
        self.interpreter.symlink_to((self.args.musl / "lib" if side == "musl" else self.args.velc) / "libc.so")

    def compare(self, run, program):
        def observe(side, label):
            # Every run gets a fresh tree at the same path.
            tree = self.work / "run"
            shutil.copytree(self.source, tree, symlinks=True)
            if self.dynamic:
                self.select(side)
            elif side == "velc":
                shutil.copy2(tree / (program + ".velc"), tree / program)
            rows = run(tree)
            tree.rename(self.work / ("run-" + label))
            return rows

        musl, velc = observe("musl", "musl"), observe("velc", "velc")
        differ, extra = differences(musl, velc)
        row = {}
        if (differ and not extra and not any(crashed(t, r) for t, r in velc)
                and all(failed(t, a) and passed(t, b) for t, a, b in differ)):
            retry, extra_retry = differences(observe("musl", "musl-repeat"), velc)
            row["musl_replay"] = {"first": differ, "different": retry + extra_retry}
            if not retry and not extra_retry:
                differ = []
        return {**row, "total": len(musl), "same": len(musl) - len(differ),
                "fail_under_musl": sum(r.startswith(("FAIL", "Error", "(absent")) for _, r in musl),
                "different": differ + extra}


def failed(test, result):
    if test == "exit" or test.endswith(" exit"):
        return result != "0"
    return result.startswith(("FAIL", "Error"))


def passed(test, result):
    """Only a test that ran and succeeded; SKIPPED, UNTESTED and unknown words are none."""
    if test == "exit" or test.endswith(" exit"):
        return result == "0"
    return result == "PASS" or result.startswith(("ok ", "exit 0:"))


def crashed(test, result):
    """A shell or a test that ended by a signal or could not start, whatever musl did."""
    code = result if test == "exit" or test.endswith(" exit") else (re.match(r"Error exit (-?\d+):", result) or [0, "0"])[1]
    return not 0 <= int(code) < 126


def differences(musl, velc):
    seen, differ = {}, []
    for test, result in velc:
        seen.setdefault(test, []).append(result)
    for test, result in musl:
        have = seen.get(test, [])
        got = have.pop(0) if have else "(absent)"
        if got != result:
            differ.append([test, result, got])
    extra = [[t, "(absent)", r] for t, rs in seen.items() for r in rs]
    return differ, extra


def one(job):
    name, mode, args = job
    try:
        result = {"lua": lua, "make": make, "busybox": busybox, "sqlite": sqlite}[name](Context(name, mode, args))
    except (RuntimeError, subprocess.TimeoutExpired) as error:
        return {"app": name, "mode": mode, "error": str(error)[-3000:]}
    return {"app": name, "mode": mode, **result}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sources", type=pathlib.Path, required=True)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="reference prefix")
    parser.add_argument("--velc", type=pathlib.Path, required=True, help="velc library directory")
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--mode", choices=("static", "dynamic"), action="append")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("apps", nargs="*", choices=[*PINS, []])
    args = parser.parse_args()
    if platform.machine() != "aarch64" or os.geteuid() == 0:
        raise SystemExit("native aarch64 and an ordinary user are required")
    args.sources, args.musl, args.velc = (p.resolve() for p in (args.sources, args.musl, args.velc))
    args.out.mkdir(parents=True, exist_ok=True)
    args.out = args.out.resolve()
    jobs = [(a, m, args) for a in args.apps or PINS for m in args.mode or ("static", "dynamic")]
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        rows = list(pool.map(one, jobs))
    for row in rows:
        (args.out / f"{row['app']}-{row['mode']}.json").write_text(json.dumps(row, indent=1) + "\n")
        if "error" in row:
            print(row["app"], row["mode"], "NOT RUN:", row["error"])
            continue
        print(row["app"], row["mode"], f"lines {row['total']}, same {row['same']}, "
              f"failing under musl {row['fail_under_musl']}, different {len(row['different'])}")
        if "musl_replay" in row:
            replay = row["musl_replay"]
            verdict = "still differs" if replay["different"] else "matches the first Velc run"
            print(f"   musl replay {verdict}; first differences: {replay['first'][:12]}")
        for item in row["different"][:12]:
            print("   ", *(str(x)[:300] for x in item), sep=" | ")
    return any("error" in r or r["different"] for r in rows)


if __name__ == "__main__":
    raise SystemExit(main())
