"""Build variants of the library and compare how threads pile up at their end.
usage: pile.py VARIANT... ; needs MUSL and SDK as "work.sh command" sets them."""
import os, pathlib, platform, re, shutil, statistics, subprocess, sys
arm = platform.machine() == "aarch64"
work = pathlib.Path("target/pile"); work.mkdir(parents=True, exist_ok=True)
LOCK, KEYS, UNIT = (pathlib.Path("crates") / p for p in ("velc-lock/src/threads.rs", "velc-thread/src/keys.rs", "velc-thread_unit/src/standalone.rs"))
ASM = pathlib.Path("crates/velc-thread_unit/src") / ("clone_aarch64.S" if arm else "clone.S")
clean = {p: p.read_text() for p in (LOCK, KEYS, UNIT, ASM)}
def sub(path, *pairs):
    text = path.read_text()
    for old, new in pairs:
        assert text.count(old) == 1, (path, old, text.count(old))
        text = text.replace(old, new)
    path.write_text(text)
def masks():
    sub(LOCK, ("            mask(!(1 << 33));\n", ""), ("            mask(u64::MAX);\n", ""),
        ("#[inline]\nfn mask(all: u64) {\n    call(14, [2, (&raw const all).expose_provenance(), 0, 8, 0, 0]);\n}\n", ""))
def spin():
    masks()
    sub(LOCK, ("            while self.word.swap(2, Acquire) != 0 {",
        "            for _ in 0..100 {\n                if self.word.load(Relaxed) != 1 { break; }\n                core::hint::spin_loop();\n            }\n            while self.word.swap(2, Acquire) != 0 {"))
def hold():
    masks()
    sub(LOCK, ("128, 2, 0, 0, 0]", "0, 2, 0, 0, 0]"), ("129, 1, 0, 0, 0]", "1, 1, 0, 0, 0]"),
        ("impl List {\n", "impl List {\n    pub fn address(&self) -> usize { self.word.as_ptr().expose_provenance() }\n"))
    sub(UNIT, ("        LIST.lock().remove(p.expose_provenance());\n        let guard = Lock::from_word(&(*p).signal_lock).guard();\n        (*p).tid.store(0, Ordering::Release);\n        drop(guard);\n", ""),
        ("        match cleanup_route(previous, robust_cleanup) {\n            1 => {\n", """        let route = cleanup_route(previous, robust_cleanup);
        let area = if route == 2 { mapping(p, seen::comer()) } else { (0, 0) };
        let mut list = LIST.lock();
        list.remove(p.expose_provenance());
        let guard = Lock::from_word(&(*p).signal_lock).guard();
        (*p).tid.store(0, Ordering::Release);
        drop(guard);
        if route == 2 {
            core::mem::forget(list);
        } else {
            drop(list);
        }
        match route {
            1 => {
"""),
        ("                let (base, length) = mapping(p, seen::comer());\n                // The stack is part of that mapping.\n                __velc_unmap_exit(base, length, 0, 0)",
         "                let (base, length) = area;\n                __velc_unmap_exit(base, length, LIST.address(), 0)"))
    if arm: sub(ASM, ("    mov x0, #0\n    mov x8, #96\n", "    mov x0, x11\n    mov x8, #96\n"))
    else: sub(ASM, ("    xor edi, edi\n    mov eax, 218\n", "    mov rdi, rdx\n    mov eax, 218\n"))
def late():
    """The end leaves the list last, but does not keep the lock."""
    hold()
    sub(UNIT, ("        if route == 2 {\n            core::mem::forget(list);\n        } else {\n            drop(list);\n        }\n", "        drop(list);\n"),
        ("LIST.address(), 0)", "0, 0)"))
def once():
    text = KEYS.read_text()
    a = text.index("#[allow(clippy::manual_map)]"); b = text.index("static STATE:")
    text = text[:a] + """#[inline(always)]
fn take<D: Send + Copy>(state: &Locked<Table<D>>, from: usize) -> (r: Option<(usize, D, *mut u8)>)
    requires from <= 128,
    ensures r matches Some(found) ==> from <= found.0 < 128,
{
    let mut i = from;
    while i < 128 && place(i).value().addr() == 0
        invariant from <= i <= 128,
        decreases 128 - i
    {
        i += 1;
    }
    if i == 128 {
        return None;
    }
    let mut held = state.enter();
    let mut found = None;
    let table = held.state_mut();
    while i < 128
        invariant from <= i <= 128, table.next < 128,
            found matches Some(f) ==> from <= f.0 < 128,
        decreases 128 - i
    {
        let place = place(i);
        let value = place.value();
        if value.addr() != 0 {
            place.set_value(ptr::null_mut());
            if let Some(dtor) = table.dtors[i] {
                found = Some((i, dtor, value));
                break;
            }
        }
        i += 1;
    }
    held.leave();
    found
}
}

""" + text[b:]
    old = text[text.index("        for i in 0..KEYS {\n"):text.index("        if !keep_round(round, called)")]
    text = text.replace(old, """        let mut from = 0;
        while let Some((i, dtor, value)) = take(&STATE, from) {
            called = true;
            from = i + 1;
            // SAFETY: the C caller gave the function for the values of this key. It
            // may use keys again, since the lock is free.
            unsafe { dtor(value.cast()) };
        }
""")
    KEYS.write_text(text)
variants = {"base": lambda: None, "masks": masks, "spin": spin, "hold": hold, "late": late, "once": once}
def build(name):
    for p, t in clean.items(): p.write_text(t)
    variants[name]()
    if arm:
        out = os.environ["WORK"] + "/run"
        cmd = ["tools/aarch64/check.sh", out, os.environ["REFS"], os.environ["VERUS"], "library"]
        lib = pathlib.Path(out) / "sdk/lib"
    else:
        cmd = ["bash", "tools/quick-build.sh", "matrix"]
        lib = pathlib.Path("target/velc")
    r = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if r.returncode:
        print("BUILD", name, r.returncode, r.stdout[-3000:], flush=True)
        if arm: subprocess.run(f"tail -n 60 {out}/log/*.failed {out}/log/build.log", shell=True)
        return
    dest = work / name; shutil.rmtree(dest, ignore_errors=True); shutil.copytree(lib, dest); link(name, dest)
exes = {}
def link(name, libs):
    ends = ([libs / "crti.o"], [libs / "crtn.o"]) if name == "musl" else ([], [])
    archive = next(p for p in (libs / "libc.a", libs / "libvelc.a") if p.exists())
    exe = work / f"pile-{name}"
    subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, libs / "crt1.o", *ends[0], work / "pile.o",
                    "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1]], check=True)
    exes[name] = exe
musl = pathlib.Path(os.environ["MUSL"])
subprocess.run(["gcc", "-O2", "-nostdinc", "-isystem", musl / "include", "-c", pathlib.Path(__file__).with_name("pile.c"), "-o", work / "pile.o"], check=True)
link("musl", musl / "lib")
for v in sys.argv[1:]: build(v)
for p, t in clean.items(): p.write_text(t)
cpus = sorted(os.sched_getaffinity(0))
print("CPUS", len(cpus), platform.machine(), platform.release(), "libraries", *exes, flush=True)
runs = int(os.environ.get("RUNS", "5"))
plans = [(m, c, b) for m in ("0 0",) for c, b in ((1, 0), (1, 1), (2, 0), (2, 2), (2, 4), (4, 0), (4, 4))]
plans += [(m, c, b) for m in ("8 0", "8 1") for c, b in ((1, 0), (2, 0), (2, 2), (4, 0))]
for mode, n, busy in plans:
    if n > len(cpus): print("SKIP", mode, n, busy); continue
    use = set(cpus[:n])
    pin = lambda: os.sched_setaffinity(0, use)
    noise = [subprocess.Popen([sys.executable, "-c", "while 1: pass"], preexec_fn=pin) for _ in range(busy)]
    rows = {e: [] for e in exes}; last = {}
    try:
        for r in range(runs):
            order = list(exes); order = order[r % len(order):] + order[:r % len(order)]
            for e in order:
                try: p = subprocess.run([exes[e], *mode.split()], stdout=subprocess.PIPE, text=True, preexec_fn=pin, timeout=90)
                except subprocess.TimeoutExpired: rows[e].append(None); continue
                f = re.match(r"made (\d+) most (\d+) mean (\d+) ms (\d+) drain (\d+) pairs (\d+) failed (\d+) ran (\d+)(.*)", p.stdout)
                rows[e].append(tuple(map(int, f.groups()[:8])) if f else None)
                if f and f[9]: last[e] = f[9]
    finally:
        for x in noise: x.kill(); x.wait()
    for e, got in rows.items():
        ok = [g for g in got if g]
        if not ok: print("ROW", mode, n, busy, e, "none"); continue
        rate = statistics.median(g[0] / max(g[3], 1) for g in ok)
        print("ROW values/dtor", mode, "cpus", n, "busy", busy, f"{e:6}", "most", sorted(g[1] for g in ok), "mean", sorted(g[2] for g in ok),
              f"made/ms {rate:.1f}", "pairs/ms", f"{statistics.median(g[5] / max(g[3], 1) for g in ok):.1f}", "failed", sum(g[6] for g in ok), "lost", len(got) - len(ok), last.get(e, ""), flush=True)
