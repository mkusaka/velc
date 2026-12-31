#!/usr/bin/env python3
"""Concrete Rust-contract witnesses for proved pthread and spawn attributes.

All mutations and allocators are used in verification-only copies. This does
not prove C object lifetime, startup provenance, or validity of null arguments
under POSIX.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import csv
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / "tools/aarch64"), str(ROOT / "tools")]
import build  # noqa: E402
import crates  # noqa: E402

PIN = "fb5279106582f89d3b3124a4650f55c31780443c"
SOURCE = Path("crates/velc-c/src/pthread.rs")


def cases():
    """Input fixture, slot type(s), arguments, in the entry's native order."""
    yield "pthread_attr_init", "", ("ThreadAttr",), "p0, Tracked(&mut t0), Tracked(IsExposed::null())"
    yield "pthread_getattr_default_np", "", ("ThreadAttr",), "p0, Tracked(&mut t0), Tracked(IsExposed::null())"
    for name in ("detachstate", "inheritsched", "schedparam", "schedpolicy", "guardsize", "stacksize"):
        typ = "usize" if name.endswith("size") else "i32"
        yield "pthread_attr_get" + name, "thread", (typ,), "&a, p0, Tracked(&mut t0)"
        value = {"stacksize": "131072", "schedparam": "&0"}.get(name, "0")
        yield "pthread_attr_set" + name, "thread", (), f"&mut a, {value}"
    yield "pthread_attr_getstack", "thread", ("VacuityStackPtr", "usize"), "&a, p0, p1, Tracked(&mut t0), Tracked(&mut t1)"
    yield "pthread_attr_setstack", "thread", (), "&mut a, core::ptr::null_mut(), 131072"
    yield "pthread_attr_getscope", "", ("i32",), "core::ptr::null(), p0, Tracked(&mut t0)"
    yield "pthread_attr_setscope", "", (), "core::ptr::null_mut(), 0"
    yield "pthread_rwlockattr_getpshared", "rw", ("i32",), "&a, p0, Tracked(&mut t0)"
    yield "pthread_rwlockattr_setpshared", "rw", (), "&mut a, 0"
    yield "pthread_rwlockattr_init", "", ("Attribute",), "p0, Tracked(&mut t0)"
    for family, get, set_ in (("barrier", ("pshared",), ("pshared",)),
                              ("cond", ("pshared", "clock"), ("pshared", "clock")),
                              ("mutex", ("pshared", "type", "protocol", "robust"), ("pshared", "type"))):
        prefix = f"pthread_{family}attr_"
        yield prefix + "init", "", ("u32",), "p0, Tracked(&mut t0)"
        for k in get:
            yield prefix + "get" + k, "word", ("i32",), "&a, p0, Tracked(&mut t0)"
        for k in set_:
            yield prefix + "set" + k, "word", (), "&mut a, 0"
    for which in ("", "mutex", "cond", "barrier", "rwlock"):
        yield f"pthread_{which}attr_destroy", "", (), "core::ptr::null_mut()"


def spawn_cases():
    prefix = "posix_spawnattr_"
    yield prefix + "init", "", ("Attr",), "p0, Tracked(&mut t0)"
    yield prefix + "destroy", "", (), "core::ptr::null_mut()"
    for name, typ, value in (("flags", "i16", "0"), ("pgroup", "i32", "0"),
                             ("sigdefault", "Sigset", "&empty"), ("sigmask", "Sigset", "&empty")):
        yield prefix + "get" + name, "spawn", (typ,), "&a, p0, Tracked(&mut t0)"
        yield prefix + "set" + name, "spawn", (), f"&mut a, {value}"
    for name in ("schedparam", "schedpolicy"):
        yield prefix + "get" + name, "", (), "core::ptr::null(), core::ptr::null_mut()"
        yield prefix + "set" + name, "", (), "core::ptr::null_mut(), " + ("0" if name == "schedpolicy" else "core::ptr::null()")
    yield "posix_spawn_file_actions_init", "action", (), ""


ACTION = '''#[allow(dead_code)]
fn vacuity_posix_spawn_file_actions_init() {
    broadcast use vstd::set_lib::range_set_properties;
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    vstd::layout::layout_for_type_is_valid::<VacuityActionsMemory>();
    let size = core::mem::size_of::<VacuityActionsMemory>();
    let align = core::mem::align_of::<VacuityActionsMemory>();
    let (base, Tracked(raw), Tracked(right)) = vstd::raw_ptr::allocate(size, align);
    let start = base.addr();
    let a = base.with_addr(start + 8) as *mut Actions;
    let addr = start + 16;
    assert(actions::seated(a));
    let ghost area = vstd::set::Set::range(addr as int, addr as int + 8);
    assert(area.subset_of(raw.dom()));
    let tracked (head, rest) = raw.split(area);
    let tracked head = head.into_typed::<VacuityActionPtr>(addr);
    let tracked mut map = vstd::map::Map::tracked_empty();
    proof { map.tracked_insert(0int, head); }
    let tracked mut cells = caller::Cells { map };
    let _ = unsafe { posix_spawn_file_actions_init(a, Tracked(&mut cells)) };
    let tracked mut used = cells.map.tracked_remove(0int);
    proof { used.leak_contents(); }
    let tracked all = used.into_raw().join(rest);
    vstd::raw_ptr::deallocate(base, size, align, Tracked(all), Tracked(right));
}
'''

FIXTURES = {
    "": "",
    "spawn": """let empty = Sigset { low: 0, tail: [MaybeUninit::new(0); 15] };
    let mut a = Attr { flags: 0, pgroup: 0, defaults: empty, mask: empty,
        priority: 0, policy: 0, function: 0, rest: [0; 56] };""",
    "word": "let mut a = 0u32;",
    "rw": "let mut a = Attribute { shared: 0, reserved: 0 };",
    "thread": """let mut a = ThreadAttr { stack: 131072, guard_size: 4096, end: 0,
        detach: 0, inherit: 0, policy: 0, priority: 0, reserved: [0; 4] };""",
}


def witness(name, fixture, slots, args, unsafe, wrong=False):
    if fixture == "action":
        return ACTION
    lines = ["#[allow(dead_code, unused_mut, unused_variables)]", f"fn vacuity_{name}() {{", FIXTURES[fixture]]
    for i, typ in enumerate(slots):
        lines.extend((f"vstd::layout::layout_for_type_is_valid::<{typ}>();",
                      f"let size{i} = core::mem::size_of::<{typ}>();",
                      f"let align{i} = core::mem::align_of::<{typ}>();",
                      f"let (b{i}, Tracked(raw{i}), Tracked(f{i})) = vstd::raw_ptr::allocate(size{i}, align{i});",
                      f"let a{i} = b{i}.addr(); let p{i} = b{i} as *mut {typ};",
                      f"let tracked mut t{i} = raw{i}.into_typed::<{typ}>(a{i});"))
    if wrong:
        if args != "p0, Tracked(&mut t0)":
            raise ValueError("the pointer control requires exactly one tracked output slot")
        lines.append("proof { t0.is_nonnull(); }")
        args = "core::ptr::null_mut(), Tracked(&mut t0)"
    call = f"{name}({args})"
    lines.append(f"let _ = {'unsafe { ' + call + ' }' if unsafe else call};")
    # The rejected call provides no post-state evidence for deallocation.
    for i in range(0 if wrong else len(slots)):
        lines.extend((f"proof {{ t{i}.leak_contents(); }}",
                      f"let tracked raw{i} = t{i}.into_raw();",
                      f"vstd::raw_ptr::deallocate(b{i}, size{i}, align{i}, Tracked(raw{i}), Tracked(f{i}));"))
    return "\n    ".join(lines) + "\n}\n"


def location(source, name):
    got = list(re.finditer(rf'^pub (unsafe )?extern "C" fn {re.escape(name)}\(', source, re.M))
    if len(got) != 1:
        raise ValueError(f"expected one explicit declaration of {name}")
    needle = got[0]
    body = source.index("\n{", needle.end())
    _, keyword, _ = source[needle.end():body].partition("\n    ensures ")
    if not keyword:
        raise ValueError(f"expected an explicit postcondition for {name}")
    at = source.index(keyword, needle.end(), body) + len(keyword)
    return at, bool(needle[1])


def wrong_spawn_return(source, post):
    body = source.index("\n{", post) + 1
    first_line = source.index("\n", body)
    end = first_line if source[first_line - 1] == "}" else source.index("\n}", first_line) + 2
    result = re.search(r"\b(0|38)\s*}\Z", source[body:end])
    if not result:
        raise ValueError("expected a terminal status of 0 or ENOSYS")
    start, stop = (body + n for n in result.span(1))
    clause = source.index(f"r == {result[1]}", post, body)
    return source[:start] + "-1" + source[stop:], 1 + source[:clause].count("\n")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--verus", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--spawn", action="store_true", help="audit the spawn attribute and action-list entries instead")
    args = p.parse_args()
    arch, start = platform.machine(), time.monotonic()
    if platform.system() != "Linux" or arch not in {"x86_64", "aarch64"}:
        raise SystemExit("use the native Linux build profile")
    verus, out = args.verus.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    unit = "spawn" if args.spawn else "velc_c"
    pattern = r"posix_spawnattr_\w+|posix_spawn_file_actions_init" if args.spawn else r"pthread_.*attr_\w+|pthread_getattr_default_np"
    source = Path("crates/velc-spawn/src/standalone.rs") if args.spawn else SOURCE
    with (ROOT / "docs/porting/proof-map.tsv").open() as f:
        names = {r["function"] for r in csv.DictReader(f, delimiter="\t") if r["unit"] == unit and r["arch"] == arch
                 and re.fullmatch(pattern, r["function"])
                 and any(r[k] == "proven by Verus" for k in ("safety", "result", "termination"))}
    rows = {row[0]: row[1:] for row in (spawn_cases() if args.spawn else cases())}
    if not names or names != rows.keys():
        raise SystemExit(f"fixture inventory changed: missing {sorted(names - rows.keys())}, extra {sorted(rows.keys() - names)}")
    src = (ROOT / source).read_text()
    at = {n: location(src, n) for n in names}
    env = {**os.environ, "VERUS_Z3_PATH": str(verus / "z3")}
    prelude = '''\nverus! {
    broadcast use vstd::layout::layout_of_primitives;
    global layout ThreadAttr is size == 56, align == 8;
    global layout Attribute is size == 8, align == 4;
    global layout usize is size == 8, align == 8;
    type VacuityStackPtr = *mut u8;
    global layout VacuityStackPtr is size == 8, align == 8;
'''
    if args.spawn:
        prelude = '''\nverus! {
    broadcast use vstd::layout::layout_of_primitives;
    global layout Attr is size == 336, align == 8;
    global layout Sigset is size == 128, align == 8;
    type VacuityActionPtr = *mut Action;
    global layout VacuityActionPtr is size == 8, align == 8;
    #[allow(dead_code)]
    #[repr(C)]
    struct VacuityActionsMemory { words: [u64; 12] }
    global layout VacuityActionsMemory is size == 96, align == 8;
'''
    with tempfile.TemporaryDirectory(prefix="attribute-vacuity-") as d:
        work = Path(d)
        below = crates.of(ROOT, work / "dependencies", verus)
        if below.make(lint=False):
            raise SystemExit("cannot seal the production imports")
        focus = ["--verify-root"] if args.spawn else ["--verify-only-module", "pthread"]
        command = [str(verus / "verus"), "--num-threads", "1", "--error-format=json", "--output-json",
                   "--time-expanded", *focus, "--verify-function"]
        if args.spawn:
            flags = [f for f in build.FLAGS if not f.startswith("--error-format=")]
            if arch == "x86_64":
                flags = [f for f in flags if f not in ("-Ctarget-feature=-outline-atomics", "-Cforce-unwind-tables=no")]
            options = ["--crate-name", "velc_spawn", "--edition", "2024", *flags, *below.imports("verus"), str(source)]
        else:
            options = [x for x in below.command("velc-c", "verus") if not x.startswith("--emit=")]
        tree = source.parents[1]

        def run(tag, selector, text, expected=None, error_line=None):
            with tempfile.TemporaryDirectory(dir=work) as copy:
                scratch = Path(copy)
                shutil.copyfile(ROOT / "rust-toolchain.toml", scratch / "rust-toolchain.toml")
                shutil.copytree(ROOT / tree, scratch / tree)
                (scratch / source).write_text(text)
                run = subprocess.run([*command, selector, *options], cwd=scratch, env=env,
                                     text=True, capture_output=True, timeout=45)
            (out / f"{tag}.json").write_text(run.stdout)
            (out / f"{tag}.log").write_text(run.stderr)
            j = json.loads(run.stdout)
            v = j["verification-results"]
            if (j["verus"]["commit"] != PIN or v["encountered-vir-error"] or v["is-verifying-entire-crate"]):
                raise ValueError(f"invalid proof scope in {tag}")
            if expected is not None:
                errs = [row for line in run.stderr.splitlines() if line.startswith("{")
                        if (row := json.loads(line)).get("level") == "error" and row.get("spans")]
                if not (run.returncode and v["errors"] and errs and all(d["message"] == expected and any(
                    s["is_primary"] and s["file_name"] == str(source) and s["line_start"] <= error_line <= s["line_end"]
                    for s in d["spans"]
                    ) for d in errs)):
                    raise ValueError(f"{tag} did not fail for {expected}: {run.stderr[-2000:]}")
                return
            groups = j["times-ms"]["smt"]["smt-run-module-times"]
            prefix = "vacuity_" if args.spawn else "pthread::vacuity_"
            entries = {r["def-path"].removeprefix(prefix) for g in groups for r in g["function-breakdown"]
                       if r["success"] and r["def-path"].startswith(prefix)}
            if (run.returncode or v["encountered-error"] or v["errors"] or entries != names
                    or (v["verified"] < len(names) if args.spawn else v["verified"] != len(names))):
                raise ValueError(f"unexpected witness inventory: {entries ^ names}: {run.stderr[-2000:]}")

        witness_text = src + prelude + "\n".join(witness(name, *rows[name], at[name][1]) for name in sorted(names)) + "}\n"
        run("witnesses", "vacuity_*", witness_text)
        print(f"{len(names)} concrete Rust-contract witnesses", flush=True)
        name = "posix_spawnattr_init" if args.spawn else "pthread_condattr_init"
        negative = src + prelude + witness(name, *rows[name], at[name][1], wrong=True) + "}\n"
        neg_line = 1 + negative[:negative.index(f"{name}(core::ptr::null_mut()", len(src))].count("\n")
        run("wrong-pointer", "vacuity_" + name, negative, "precondition not satisfied", neg_line)
        print("negative witness: null did not match an allocated writable slot", flush=True)

        def refuse(name):
            offset = at[name][0]
            mutant = src[:offset] + "\n        false,\n        " + src[offset:]
            line = 2 + src[:offset].count("\n")
            run(name, name, mutant, "postcondition not satisfied", line)
            if args.spawn:
                bad_body, status_line = wrong_spawn_return(src, offset)
                run(f"{name}-wrong-status", name, bad_body, "postcondition not satisfied", status_line)
            return name

        with ThreadPoolExecutor(4) as pool:
            for n in pool.map(refuse, sorted(names)):
                controls = "false postcondition and wrong status refused" if args.spawn else "false postcondition refused"
                print(f"{n}: {controls}", flush=True)
        below.imports("verus")
    print(f"{len(names)}/{len(names)} {unit} attributes audited in {time.monotonic()-start:.1f}s")


if __name__ == "__main__":
    main()
