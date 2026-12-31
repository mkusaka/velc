#!/usr/bin/env python3
"""Run programs that need an optional function of the library, and compare them with musl.

usage: needs.py MUSL OBJECTS LIB [--wrong] [UNIT...]
MUSL is an install prefix, OBJECTS has the units, LIB has crt1.o and libc.a (or libvelc.a).

An optional function (a hook, see README.md) has a default, and a program only gets the function if
something loads it. If it does not, the program goes on without an error and does the wrong thing. Each
case of needs.c is linked with musl, with the archive and with an archive of the whole units,
where each use of a unit loads all of it. All three have to print the same and end in the same way.

--wrong cuts the objects without the rule for hooks, and without the reference from the code that finds
a locale to the function that translates. Each tagged hook must then cause a difference.
The kernel can recover a robust mutex even without the drain; wrong.py checks that edge structurally.
"""
import argparse
import concurrent.futures as futures
import importlib.util
import os
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT / "tools"), str(HERE)]
sys.dont_write_bytecode = True
import archive_check as check  # noqa: E402
import split_unit  # noqa: E402
import wrong  # noqa: E402

spec = importlib.util.spec_from_file_location("locale_run", ROOT / "tests/aarch64/locale/run.py")
locale = importlib.util.module_from_spec(spec)
spec.loader.exec_module(locale)

LOCALE = [*({"SET": s, "READ": r} for s in (0, 3) for r in range(3)), *({"SET": s, "READ": r} for s in (1, 2) for r in range(3, 14))]
GATES = ["__velc_stdio_fork_gate", "__velc_locale_fork_gate", "__velc_gettext_fork_gate", "__velc_gettext_fork_gate", "__velc_timezone_fork_gate",
         "__velc_syslog_fork_gate", "__velc_mntent_fork_gate", "__velc_abort_fork_gate", "__velc_locale_fork_gate", "__velc_stdio_fork_gate", "__velc_alloc_fork_gate"]
# [(hook, defines)]. No hook: the case only has to be the same.
CASES = [("__velc_run_exit_hooks", {"ATEXIT": 1}), *(("__velc_lctrans", d) for d in LOCALE), ("__gettextdomain", {"DOMAIN": 1}),
         *(("__velc_stdio_exit", {"OPEN": n}) for n in range(14)), *(("__velc_aio_close", {"AIO": n}) for n in range(2)),
         *((hook, {"FORK": n}) for n, hook in enumerate(GATES)), *(("__velc_stdio_thread_end", {"HELD": n}) for n in range(2)),
         ("__velc_dl_thread_cleanup", {"DIAGNOSTIC": 1}),
         *(("__velc_tsd_destructors" if n in (0, 1, 2, 3, 5) else "", {"THREAD": n}) for n in range(7))]


def run(*command):
    done = subprocess.run([str(c) for c in command], capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(f"{' '.join(map(str, command))}\n{done.stderr[-2000:]}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("musl", type=pathlib.Path)
    p.add_argument("objects", type=pathlib.Path)
    p.add_argument("lib", type=pathlib.Path)
    p.add_argument("units", nargs="*")
    p.add_argument("--wrong", action="store_true")
    a = p.parse_args()
    tagged = {h for h, _ in CASES if h}
    # The thread-creation gates need interpreter startup, not a static public caller.
    expected = set(check.NEEDS) - {"__velc_robust_cleanup", *check.X86_HOOKS}
    if tagged != expected:
        raise SystemExit(f"hook tags disagree with NEEDS: {sorted(tagged ^ expected)}")
    units = a.units or sorted(q.stem for q in a.objects.glob("*.o") if q.stem != "ldso")
    objects = {u: (a.objects / f"{u}.o").read_bytes() for u in units}
    archive = next(q for q in (a.lib / "libc.a", a.lib / "libvelc.a") if q.exists())
    bad, noticed = [], set()
    with tempfile.TemporaryDirectory(prefix="velc-needs-") as work:
        work = pathlib.Path(work)
        whole = work / "whole.a"
        whole.write_bytes(wrong.write([(f"{u}.o", b) for u, b in objects.items()]))
        if a.wrong:
            archive = work / "wrong.a"
            objects["mb"] = wrong.forget(objects["mb"], "__velc_lctrans", "__velc_locale_name")
            objects["stdio"] = wrong.forget(objects["stdio"], "__velc_stdio_thread_end", "__velc_stdio_exit")
            objects["dl"] = wrong.forget(objects["dl"], "__velc_dl_thread_cleanup", "__velc_dl_post")
            archive.write_bytes(wrong.write(split_unit.archive(objects, serve=False)))
        for name in ("files", "text"):
            (work / name).mkdir()
        locale.locale_files(work / "files")
        text = locale.catalogues(work / "text")
        (work / "mounts").write_text("a b c d 0 0\n" * 50)
        lib = a.musl / "lib"
        sides = {"musl": ([lib / "crt1.o", lib / "crti.o"], lib / "libc.a", [lib / "crtn.o"]),
                 "cut": ([a.lib / "crt1.o"], archive, []), "whole": ([a.lib / "crt1.o"], whole, [])}

        def one(case):
            hook, defines = case
            name = "-".join(f"{k}{v}" for k, v in defines.items())
            run("gcc", "-std=gnu11", "-O1", "-fno-builtin", "-fno-pie", "-w", "-nostdinc", "-isystem", a.musl / "include",
                *(f"-D{k}={v}" for k, v in defines.items()), "-c", HERE / "needs.c", "-o", work / f"{name}.o")
            extra = []
            if "ATEXIT" in defines:
                # Only the constructor in a separate object refers to the registration APIs.
                extra = [work / "empty.o"]
                run("gcc", "-c", HERE / "programs/empty.c", "-o", *extra)
            seen = {}
            for side, (first, libc, last) in sides.items():
                program = work / f"{name}-{side}"
                run("gcc", "-static", "-no-pie", "-nostdlib", "-o", program, *first, *extra, work / f"{name}.o",
                    "-Wl,--start-group", libc, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *last)
                with open(work / "mounts", "rb", buffering=0) as given:
                    # One name for all, since getopt prints it.
                    args = ["drain"] if "DIAGNOSTIC" in defines and side == "musl" else [text, work / "mounts"]
                    done = subprocess.run(["program", *args], executable=program, stdin=given, capture_output=True, timeout=300,
                                          env={"MUSL_LOCPATH": str(work / "files/first"), "PATH": os.environ["PATH"]})
                    seen[side] = done.returncode, done.stdout, done.stderr, given.tell()
            return name, hook, seen
        with futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            for name, hook, seen in pool.map(one, CASES):
                if hook == "__velc_dl_thread_cleanup" and seen["musl"][0] != 0:
                    raise SystemExit(f"diagnostic reference probe did not run successfully: {seen['musl']}")
                same = seen["cut"] == seen["musl"]
                if not same:
                    noticed.add(hook)
                    print(f"{'noticed' if a.wrong else 'DIFFERENT'} {name} ({hook or 'no hook'}): musl {seen['musl']}, velc {seen['cut']}")
                    bad += [name]
                if seen["whole"] != seen["musl"]:
                    print(f"DIFFERENT {name}: musl {seen['musl']}, whole units {seen['whole']}")
                    bad += [name]
                    noticed.add("whole units")
    if a.wrong:
        missed = tagged - noticed
        print(f"{len(CASES)} programs; without the rule each tagged hook is missed by one of them" if not missed else f"nothing notices that these are lost: {sorted(missed)}")
        return bool(missed or "whole units" in noticed)
    print(f"{len(CASES)} programs, {len(set(bad))} different")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
