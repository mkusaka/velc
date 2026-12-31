#!/usr/bin/env python3
"""A program that uses what an optional hook serves has to get the hook.

usage: hooks.py OBJECTS LIB [--ld LD]     LIB has crt1.o and libc.a (or libvelc.a)

Some units call a function only if it is there, such as the flush of stdio at exit: a weak
default is replaced if a program loads the strong one for another reason. A cut of the
archive may separate the hook from the state that it serves. Then nothing loads it, and the
output of a program is lost without an error. That happened to the first version of the cut.

The hooks are found in the objects: each strong name that is weak in another unit. The state of
a hook is what it reaches in its unit and can be written. For each public function that
reaches this state, and for those of NEEDS in archive_check.py, one program is linked that uses only this function. The linker says from which member
the hook came. A program without any of them must have the default. Another program has the member of
the hook and all callers of the default: all of them have to call the hook. The same test must fail
with an archive cut without the rule (--wrong).
"""
import argparse
import concurrent.futures as futures
import os
import pathlib
import re
import struct
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "tools"), str(pathlib.Path(__file__).resolve().parent)]
sys.dont_write_bytecode = True
import archive_check as check  # noqa: E402
import wrong  # noqa: E402

# They reach only state of another unit that a hook uses too, but that it does not serve: the clock of the
# kernel for aio_suspend, the features of the processor for the two others.
APART = {"aio_suspend", "nl_langinfo_l", "__nl_langinfo_l"}
# What decides whether a link of a host or query function is right.
HOST_PROBES = ("__velc_lookup_name", "__velc_reverse_name", "gethostbyname2")
QUERY_PROBES = ("res_mkquery", "dn_comp")
PROBES = {*HOST_PROBES, *QUERY_PROBES}


class Library:
    def __init__(self, objects):
        self.files = {u: check.Elf(blob, u) for u, blob in objects.items()}
        self.strong, self.weak = {}, {}
        for u, f in self.files.items():
            for s in f.symbols:
                if s.bind == check.WEAK:
                    self.weak.setdefault(s.name, set()).add(u)
                if s.bind != check.LOCAL and s.shndx and (s.bind == check.GLOBAL or s.name not in self.strong):
                    self.strong[s.name] = u, s.shndx
        self.hooks = {n: self.strong[n] for n, units in self.weak.items()
                      if n in self.strong and units - {self.strong[n][0]} and self.bind(n) == check.GLOBAL}

    def bind(self, name):
        u, i = self.strong[name]
        return next(s.bind for s in self.files[u].symbols if s.name == name and s.shndx == i)

    def reach(self, start):
        seen, todo = {start}, [start]
        while todo:
            u, i = todo.pop()
            f = self.files[u]
            for _, n, _, _ in f.relocations.get(i, ()):
                s = f.symbols[n]
                to = (u, s.shndx) if s.shndx else self.strong.get(s.name)
                if to and to not in seen:
                    seen.add(to)
                    todo.append(to)
        return seen

    def written(self, places):
        def section(p):
            return self.files[p[0]].sections[p[1]]
        return {p for p in places if section(p).flags & 1 and not section(p).name.startswith(".data.rel.ro")}


def host_links(hosts):
    """The host functions whose program has not exactly the lookups that they need.

    They share the loop that enlarges the buffer, which must not pull in the opposite
    lookup, nor the entry gethostbyname2, which a program may replace.
    """
    forward, reverse = {"__velc_lookup_name"}, {"__velc_reverse_name"}
    want = {"getaddrinfo": forward, "gethostbyname": forward, "gethostbyname2": forward | {"gethostbyname2"},
            "gethostbyname_r": forward, "gethostbyname2_r": forward,
            "getnameinfo": reverse, "gethostbyaddr": reverse, "gethostbyaddr_r": reverse}
    probes = set().union(*want.values())
    return sorted(name for name in want.keys() | hosts.keys()
                  if name not in want or name not in hosts or hosts[name] & probes != want[name])


def query_links(queries):
    """The first question has no earlier names to compress against."""
    roots = {"res_mkquery", "dn_comp"}
    return sorted(name for name in roots | queries.keys()
                  if name not in roots or name not in queries or queries[name] & roots != {name})


def names(path):
    """The exact defined and undefined names of a file, from its symbol table: a name may contain any byte but zero."""
    blob = path.read_bytes()
    (at,), (size, count) = struct.unpack_from("<Q", blob, 40), struct.unpack_from("<HH", blob, 58)
    heads = [struct.unpack_from("<IIQQQQIIQQ", blob, at + size * i) for i in range(count)]
    (table,) = [h for h in heads if h[1] == 2]
    strings = heads[table[6]][4]
    found = set(), set()
    for name, info, _, shndx, _, _ in struct.iter_unpack("<IBBHQQ", blob[table[4]:table[4] + table[5]]):
        if name and info & 15 not in (3, 4):  # neither a section nor a file
            found[not shndx].add(blob[strings + name:blob.index(b"\0", strings + name)].decode(errors="surrogateescape"))
    return found


def release_link(name, defined, undefined):
    """Whether only a dispatcher that can release a listed mutex has the special paths, and has their definition."""
    if name in {"pthread_mutex_unlock", "mtx_unlock", "pthread_cond_wait"}:
        return any("release_listed" in n for n in defined)
    return not any("release_listed" in n for n in defined | undefined)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("objects", type=pathlib.Path)
    p.add_argument("lib", type=pathlib.Path)
    p.add_argument("units", nargs="*")
    p.add_argument("--ld", default="ld", help="the linker with its first arguments")
    p.add_argument("--wrong", action="store_true", help="cut the objects without the rule; the test has to fail")
    a = p.parse_args()
    units = a.units or sorted(q.stem for q in a.objects.glob("*.o") if q.stem != "ldso")
    objects = {u: (a.objects / f"{u}.o").read_bytes() for u in units}
    library = Library(objects)
    archive = next(q for q in (a.lib / "libc.a", a.lib / "libvelc.a") if q.exists())
    bad, count = [], 0
    with tempfile.TemporaryDirectory(prefix="velc-hooks-") as work:
        work = pathlib.Path(work)
        if a.wrong:
            import split_unit
            archive = work / "wrong.a"
            archive.write_bytes(wrong.write(split_unit.archive(objects, serve=False)))
        # An object that only has main. -u asks for the function.
        machine = next(iter(library.files.values())).machine
        ret = {183: b"\xc0\x03\x5f\xd6", 62: b"\xc3"}[machine]
        import split_unit as writer
        blank = writer.Section("", 0, 0, 0, 0, 0, 0, 0, 0, 0, b"")
        text = blank._replace(name=".text", type=1, flags=6, size=len(ret), align=4, data=ret)
        note = blank._replace(name=".note.GNU-stack", type=1, align=1)
        (work / "main.o").write_bytes(writer.emit(machine, 0, [(text, []), (note, [])], {"main": writer.Symbol("main", 1, 2, 0, 1, 0, len(ret))}))

        def link(hook, used):
            run = subprocess.run([*a.ld.split(), "-static", "--gc-sections", "-z", "noexecstack", "-o", os.devnull, "-y", hook, *(["-u", used] if used else []),
                                  a.lib / "crt1.o", work / "main.o", "--start-group", archive, *GCC, "--end-group"], capture_output=True, text=True)
            if run.returncode:
                raise SystemExit(f"no link with {used}: {run.stderr[-500:]}")
            # The default is a definition in the member of its user. The hook is in a member of its unit.
            return any(re.search(rf"\({re.escape(library.hooks[hook][0])}[-.][^)]*\): definition of {hook}\b", line) for line in (run.stdout + run.stderr).splitlines())

        if not a.wrong:
            if "main" not in names(a.lib / "crt1.o")[1] or "main" not in names(work / "main.o")[0]:
                bad.append("main was NOT found as undefined in crt1.o and defined in main.o")
            # Another name with main on a line of its own is no definition of main.
            (work / "other.o").write_bytes(writer.emit(machine, 0, [(text, []), (note, [])], {
                "other": writer.Symbol("other\nmain", 1, 2, 0, 1, 0, len(ret)), "main": writer.Symbol("main", 2, 0, 0, 0, 0, 0)}))
            if names(work / "other.o") != ({"other\nmain"}, {"main"}):
                bad.append("a name with a line break was NOT kept whole")
            if release_link("mtx_unlock", {"mtx_unlock"}, {"release_listed"}) or release_link("pthread_create", set(), {"release_listed"}):
                bad.append("an undefined release path was NOT refused")

            def linked(name):
                exe = work / name
                subprocess.run([*a.ld.split(), "-static", "-z", "noexecstack", "-o", exe, "-u", name,
                                a.lib / "crt1.o", work / "main.o", "--start-group", archive, *GCC, "--end-group"], check=True)
                defined, undefined = names(exe)
                # -u alone can leave the requested symbol undefined.
                if name not in defined:
                    bad.append(f"no definition of {name} in its link")
                # A reference is a dependency too, even if it is weak and nothing defines it.
                for symbol in sorted(undefined & PROBES):
                    bad.append(f"{symbol} is undefined in the link of {name}")
                return defined, undefined

            # The mutex may have been initialized in another process. Only dispatchers
            # that can release it need the special paths, independent of attribute calls.
            for name in ("pthread_create", "pthread_mutex_init", "pthread_mutex_lock", "pthread_mutex_destroy",
                         "pthread_mutex_unlock", "mtx_unlock", "pthread_cond_wait"):
                defined, undefined = linked(name)
                if not release_link(name, defined, undefined):
                    bad.append(f"wrong special unlock linkage for {name}")
                if name == "pthread_create" and "__velc_free" in defined:
                    bad.append("thread creation alone loads the diagnostic buffer deallocator")
                count += 1

            hosts = {name: linked(name)[0] for name in (
                "getaddrinfo", "getnameinfo", "gethostbyname", "gethostbyname2",
                "gethostbyaddr", "gethostbyname_r", "gethostbyname2_r", "gethostbyaddr_r")}
            queries = {name: linked(name)[0] for name in ("res_mkquery", "dn_comp")}
            for links, wrong_links, probes in (
                (hosts, host_links, HOST_PROBES),
                (queries, query_links, QUERY_PROBES),
            ):
                bad += [f"wrong linkage for {name}" for name in wrong_links(links)]
                # Refuse exactly the missing link or the link with one symbol too many or too few.
                for name in links:
                    if wrong_links({k: v for k, v in links.items() if k != name}) != [name]:
                        bad.append(f"the missing link of {name} was NOT refused")
                    for symbol in probes:
                        if wrong_links({**links, name: links[name] ^ {symbol}}) != [name]:
                            bad.append(f"a wrong {symbol} in the link of {name} was NOT refused")
                count += len(links)

        rows, _ = check.members(archive.read_bytes())
        parts = [(name, blob, check.Elf(blob, name)) for name, blob in rows]

        def together(hook):
            """The size of what is called in a program with the hook and the callers of the default, and what it should be."""
            unit = library.hooks[hook][0]
            blob, size = next((b, s.size) for n, b, f in parts if n.startswith(unit + "-") for s in f.symbols if s.name == hook and s.bind == check.GLOBAL and s.shndx)
            (work / f"{hook}.o").write_bytes(blob)
            callers = {next((s.name for s in f.symbols if s.bind == check.GLOBAL and s.shndx), None) for n, _, f in parts
                       if any(s.name == hook and s.bind == check.WEAK and s.shndx for s in f.symbols)} - {None}
            out = work / f"{hook}.exe"
            run = subprocess.run([*a.ld.split(), "-static", "-z", "noexecstack", "-o", out, *(x for c in callers for x in ("-u", c)),
                                  a.lib / "crt1.o", work / "main.o", work / f"{hook}.o", "--start-group", archive, *GCC, "--end-group"], capture_output=True, text=True)
            if run.returncode:
                return f"no link: {run.stderr[-300:]}", size
            shown = subprocess.run([*NM, "-S", out], check=True, capture_output=True, text=True).stdout
            sizes = [int(m[1], 16) for m in re.finditer(rf"^\S+ (\S+) \S {hook}$", shown, re.M)]
            return (sizes[0] if len(sizes) == 1 and callers else f"{sizes} for {callers}"), size
        jobs = []
        for hook, place in sorted(library.hooks.items()):
            state = library.written(library.reach(place))
            own = {q for q in state if q[0] == place[0]}
            if not own and not check.NEEDS.get(hook):
                bad.append(f"{hook} has no state in its unit and no function in NEEDS; nothing can load it")
            users = []
            for name, start in library.strong.items():
                if start[0] != place[0] or name.startswith(("_R", "_ZN")) or name in library.hooks:
                    continue
                reached = library.reach(start)
                if hook == "__velc_run_exit_hooks" and name in ("__velc_exit_fork_gate", "at_quick_exit", "quick_exit"):
                    # They share the gate alone. None must pull the ordinary drain.
                    jobs.append((hook, name, False))
                elif hook == "__velc_robust_cleanup" and name in {"pthread_mutex_destroy", "pthread_mutex_unlock", "__pthread_mutex_unlock", "mtx_unlock"}:
                    # They share the VM gate, but never register a list. Verify that no drain is linked.
                    jobs.append((hook, name, False))
                elif reached & own or (hook in {"__velc_robust_cleanup", "__velc_dl_thread_cleanup"} and place in reached):
                    users.append(name)
                elif reached & state and name not in APART:
                    bad.append(f"{name} reaches state that {hook} uses, but only in another unit")
            users += [n for n in check.NEEDS.get(hook, ()) if n not in users]
            jobs += [(hook, "", False), *((hook, u, True) for u in users)]
            count += 1
            got, want = together(hook)
            if got != want:
                bad.append(f"with the hook {hook} in the program, its callers have something else: {got}, not {want}")
            print(f"{hook} of {place[0]}: {len(own)} sections of state, {len(users)} functions use it")
        with futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            for (hook, used, want), got in zip(jobs, pool.map(lambda j: link(*j[:2]), jobs)):
                count += 1
                if got != want:
                    bad.append(f"a program with {used} has no {hook}" if want else f"a program with {used or 'no calls'} has {hook}")
    for line in bad[:40]:
        print(" ", line)
    print(f"{len(library.hooks)} hooks, {count} programs, {len(bad)} wrong")
    if a.wrong:
        lost = any("has no __velc_stdio_exit" in line for line in bad)
        print("the archive without the rule is refused" if lost else "the archive without the rule was NOT refused")
        return not lost
    return bool(bad) or not library.hooks


GCC, NM = [], os.environ.get("NM", "nm").split()
if __name__ == "__main__":
    try:
        GCC = [subprocess.run(["gcc", "-print-libgcc-file-name"], check=True, capture_output=True, text=True).stdout.strip()]
        GCC = [g for g in GCC if g.endswith("libgcc.a") and sys.platform == "linux"]
    except OSError:
        pass
    sys.exit(main())
