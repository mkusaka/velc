#!/usr/bin/env python3
"""Concrete Rust-contract witnesses for the proved pthread attribute entries.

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
sys.path.insert(0, str(ROOT / "tools"))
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


FIXTURES = {
    "": "",
    "word": "let mut a = 0u32;",
    "rw": "let mut a = Attribute { shared: 0, reserved: 0 };",
    "thread": """let mut a = ThreadAttr { stack: 131072, guard_size: 4096, end: 0,
        detach: 0, inherit: 0, policy: 0, priority: 0, reserved: [0; 4] };""",
}


def witness(name, fixture, slots, args, unsafe, wrong=False):
    lines = ["#[allow(dead_code, unused_mut, unused_variables)]", f"fn vacuity_{name}() {{", FIXTURES[fixture]]
    for i, typ in enumerate(slots):
        lines.extend((f"vstd::layout::layout_for_type_is_valid::<{typ}>();",
                      f"let size{i} = core::mem::size_of::<{typ}>();",
                      f"let align{i} = core::mem::align_of::<{typ}>();",
                      f"let (b{i}, Tracked(raw{i}), Tracked(f{i})) = vstd::raw_ptr::allocate(size{i}, align{i});",
                      f"let a{i} = b{i}.addr(); let p{i} = b{i} as *mut {typ};",
                      f"let tracked mut t{i} = raw{i}.into_typed::<{typ}>(a{i});"))
    if wrong:
        if name != "pthread_condattr_init" or args != "p0, Tracked(&mut t0)":
            raise ValueError("only the condition-attribute pointer control is supported")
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


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--verus", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    arch, start = platform.machine(), time.monotonic()
    if platform.system() != "Linux" or arch not in {"x86_64", "aarch64"}:
        raise SystemExit("use the native Linux build profile")
    verus, out = args.verus.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    with (ROOT / "docs/porting/proof-map.tsv").open() as f:
        names = {r["function"] for r in csv.DictReader(f, delimiter="\t") if r["unit"] == "velc_c" and r["arch"] == arch
                 and re.fullmatch(r"pthread_.*attr_\w+|pthread_getattr_default_np", r["function"])
                 and any(r[k] == "proven by Verus" for k in ("safety", "result", "termination"))}
    rows = {row[0]: row[1:] for row in cases()}
    if names != rows.keys():
        raise SystemExit(f"fixture inventory changed: missing {sorted(names - rows.keys())}, extra {sorted(rows.keys() - names)}")
    src = (ROOT / SOURCE).read_text()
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
    with tempfile.TemporaryDirectory(prefix="pthread-vacuity-") as d:
        work = Path(d)
        below = crates.of(ROOT, work / "dependencies", verus)
        if below.make(lint=False):
            raise SystemExit("cannot seal the production imports")
        command = [str(verus / "verus"), "--num-threads", "1", "--error-format=json", "--output-json",
                   "--time-expanded", "--verify-only-module", "pthread", "--verify-function"]
        options = [x for x in below.command("velc-c", "verus") if not x.startswith("--emit=")]

        def run(tag, selector, text, expected=None, error_line=None):
            with tempfile.TemporaryDirectory(dir=work) as copy:
                scratch = Path(copy)
                shutil.copyfile(ROOT / "rust-toolchain.toml", scratch / "rust-toolchain.toml")
                shutil.copytree(ROOT / "crates/velc-c", scratch / "crates/velc-c")
                (scratch / SOURCE).write_text(text)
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
                    s["file_name"] == str(SOURCE) and s["line_start"] == error_line for s in d["spans"]
                    ) for d in errs)):
                    raise ValueError(f"{tag} did not fail for {expected}: {run.stderr[-2000:]}")
                return
            groups = j["times-ms"]["smt"]["smt-run-module-times"]
            prefix = "pthread::vacuity_"
            entries = {r["def-path"].removeprefix(prefix) for g in groups for r in g["function-breakdown"]
                       if r["success"] and r["def-path"].startswith(prefix)}
            if (run.returncode or v["encountered-error"] or v["errors"] or entries != names
                    or v["verified"] != len(names)):
                raise ValueError(f"unexpected witness inventory: {entries ^ names}: {run.stderr[-2000:]}")

        witness_text = src + prelude + "\n".join(witness(name, *rows[name], at[name][1]) for name in sorted(names)) + "}\n"
        run("witnesses", "vacuity_*", witness_text)
        print(f"{len(names)} concrete Rust-contract witnesses", flush=True)
        name = "pthread_condattr_init"
        negative = src + prelude + witness(name, *rows[name], at[name][1], wrong=True) + "}\n"
        neg_line = 1 + negative[:negative.index("let _ = pthread_condattr_init", len(src))].count("\n")
        run("wrong-pointer", "vacuity_" + name, negative, "precondition not satisfied", neg_line)
        print("negative witness: null did not match an allocated writable slot", flush=True)

        def refuse(name):
            offset = at[name][0]
            mutant = src[:offset] + "false, " + src[offset:]
            line = 1 + src[:offset].count("\n")
            run(name, name, mutant, "postcondition not satisfied", line)
            return name

        with ThreadPoolExecutor(4) as pool:
            for n in pool.map(refuse, sorted(names)):
                print(f"{n}: false postcondition refused", flush=True)
        below.imports("verus")
    print(f"{len(names)}/{len(names)} pthread attributes audited in {time.monotonic()-start:.1f}s")


if __name__ == "__main__":
    main()
