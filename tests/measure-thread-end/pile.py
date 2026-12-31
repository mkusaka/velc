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
def count():
    sub(LOCK, ("    word: AtomicI32::new(0),\n    first", "    word: AtomicI32::new(0),\n    waiters: AtomicU32::new(0),\n    first"),
        ("    word: AtomicI32,\n    first", "    word: AtomicI32,\n    waiters: AtomicU32,\n    first"),
        ("            while self.word.swap(2, Acquire) != 0 {", "            self.waiters.fetch_add(1, SeqCst);\n            while self.word.compare_exchange(0, 1, SeqCst, SeqCst).is_err() {"),
        ("128, 2, 0, 0, 0]", "128, 1, 0, 0, 0]"),
        ("            }\n            mask(u64::MAX);", "            }\n            self.waiters.fetch_sub(1, Relaxed);\n            mask(u64::MAX);"),
        ("        if self.0.word.swap(0, Release) == 2 {", "        self.0.word.swap(0, SeqCst);\n        if self.0.waiters.load(SeqCst) != 0 {"),
        ("    LIST.word.store(0, Relaxed);\n", "    LIST.word.store(0, Relaxed);\n    LIST.waiters.store(0, Relaxed);\n"))
def free():
    text = KEYS.read_text()
    a = text.index("/// Empty a slot of this thread."); b = text.index("static STATE:")
    text = text[:a] + """}

struct End {
    made: core::sync::atomic::AtomicUsize,
    dtor: AtomicPtr<c_void>,
}
static ENDS: [End; KEYS] = [const {
    End {
        made: core::sync::atomic::AtomicUsize::new(0),
        dtor: AtomicPtr::new(ptr::null_mut()),
    }
}; KEYS];
fn take(i: usize) -> Option<(Dtor, *mut u8)> {
    use core::sync::atomic::Ordering::{AcqRel, Acquire};
    let place = place(i);
    if place.value().is_null() {
        return None;
    }
    let end = &ENDS[i];
    let made = end.made.load(Acquire);
    let dtor = end.dtor.load(Acquire);
    let value = place.0.swap(ptr::null_mut(), AcqRel);
    if value.is_null() || dtor.is_null() || end.made.load(Relaxed) != made {
        return None;
    }
    // SAFETY: key_create put it there.
    Some((unsafe { core::mem::transmute::<*mut c_void, Dtor>(dtor) }, value))
}

""" + text[b:]
    KEYS.write_text(text)
    sub(KEYS, ("take(&STATE, i)", "take(i)"),
        ("pub fn key_create(dtor: Option<Dtor>) -> Option<Key> {\n    make(&STATE, dtor)\n", "pub fn key_create(dtor: Option<Dtor>) -> Option<Key> {\n    make(&STATE, dtor, |i| {\n        let p = dtor.map_or(ptr::null_mut(), |d| d as *mut c_void);\n        ENDS[i].dtor.store(p, core::sync::atomic::Ordering::Release);\n    })\n"),
        ("fn make<D: Send>(state: &Locked<Table<D>>, dtor: Option<D>) -> (r: Option<Key>)\n    ensures", "fn make<D: Send, F: Fn(usize)>(state: &Locked<Table<D>>, dtor: Option<D>, f: F) -> (r: Option<Key>)\n    requires forall |i: usize| f.requires((i,)),\n    ensures"),
        ("        table.dtors[i] = dtor;\n", "        table.dtors[i] = dtor;\n        f(i);\n"),
        ("    // SAFETY: a thread has its own record.\n    unsafe { slot(record(), i) }.store(ptr::null_mut(), Relaxed);\n", "    // SAFETY: a thread has its own record.\n    unsafe { slot(record(), i) }.store(ptr::null_mut(), Relaxed);\n    ENDS[i].made.fetch_add(1, core::sync::atomic::Ordering::Release);\n"))
def both(): count(); free()
def all(): free(); flow()
def flow():
    """base, count and hold together"""
    count()
    keep = LOCK.read_text()
    LOCK.write_text(clean[LOCK]); hold(); LOCK.write_text(keep)
    sub(LOCK, ("128, 1, 0, 0, 0]", "0, 1, 0, 0, 0]"), ("129, 1, 0, 0, 0]", "1, 1, 0, 0, 0]"),
        ("impl List {\n", "impl List {\n    pub fn address(&self) -> usize { self.word.as_ptr().expose_provenance() }\n"))
def base():
    here = pathlib.Path(__file__).parent
    LOCK.write_text((here / "threads.rs.base").read_text()); KEYS.write_text((here / "keys.rs.base").read_text())
variants = {"new": lambda: None, "old": base, "all": all, "count": count, "free": free, "both": both, "flow": flow, "base": lambda: None, "masks": masks, "spin": spin, "hold": hold, "late": late, "once": once}
def build(name):
    for p, t in clean.items(): p.write_text(t)
    variants[name]()
    subprocess.run(["rustfmt", "--edition", "2024", "--config", "skip_children=true", LOCK, KEYS, UNIT], check=False)
    if arm:
        out = os.environ["WORK"] + "/run"
        cmd = ["tools/aarch64/check.sh", out, os.environ["REFS"], os.environ["VERUS"], "library"]
        lib = pathlib.Path(out) / "sdk/lib"
    else:
        cmd = ["bash", "tools/quick-build.sh", "matrix"]
        lib = pathlib.Path("target/velc")
    r = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if r.returncode:
        print("BUILD", name, r.returncode, "\n".join(l for l in r.stdout.splitlines() if not l.endswith("as it is now"))[-3500:], flush=True)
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
plans += [(m, c, b) for m in ("8 0", "8 1") for c, b in ((1, 0), (2, 0), (2, 2), (4, 0), (4, 4))]
if os.environ.get("PLANS") == "none": plans = []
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

got = {e: [] for e in exes}
for r in range(12):
    order = list(exes); order = order[r % len(order):] + order[:r % len(order)]
    for e in order:
        out = subprocess.run([exes[e]], stdout=subprocess.PIPE, text=True, preexec_fn=lambda: os.sched_setaffinity(0, set(cpus[-1:])), check=True).stdout.split()
        got[e].append([float(x) for x in out[1:5]])
for e, x in got.items():
    print("ROW COST one processor, ns: pair of keys, thread, thread with a value, pair of keys with a list", e, [statistics.median(col) for col in zip(*x)])