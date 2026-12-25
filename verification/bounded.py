#!/usr/bin/env python3
"""Check shipped code that has no Verus proof with Kani.

usage: bounded.py --kani DIR --vstd DIR --out DIR [--jobs N] [--long | HARNESS ...]

A harness is in verification/bounded and is part of its unit in a build with
cfg(kani) only. Kani tries every value of the inputs that the harness names, up
to the bounds on loops and sizes that it names too: that is a proof for those
inputs, and nothing for others. Threads and assembly are outside of it. DIR of
--vstd is the source of vstd at the pinned Verus commit; its macro removes the
contracts. Each wrong version in ROWS must fail.
"""
import argparse
import concurrent.futures as futures
import os
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
VERSION = "0.69.0"
HARNESSES = {
    "alloc": "pool::keeps_blocks_apart pool::trims_only_an_idle_slab",
    "avl": "repair_any_node insert_into_any_tree delete_from_any_tree",
    "mb": "multibyte::read_character multibyte::write_character multibyte::read_utf16 multibyte::write_utf16",
    "quad": "compare negate from_double from_float to_double to_float from_integer to_integer add_special",
    "regex": "buffer::grow_from_nothing buffer::grow_a_block buffer::shrink buffer::filled",
    "search": "queue_links linear_search table_of_any_keys table_grows",
    "wait": "queue_keeps_the_order",
}
# These need 2 to 20 minutes each and run only if they are named.
LONG = {"quad": "add_far add_apart add_near"}
# Unit, file, right, wrong, harness that must fail.
ROWS = [
    ("alloc", "pool.rs", "state.base = ptr::null_mut();\n            }", "}", "pool::trims_only_an_idle_slab"),
    ("alloc", "pool.rs", "unsafe { state.base.add(placement.data) }", "unsafe { state.base.add(placement.data + 16) }",
     "pool::keeps_blocks_apart"),
    ("alloc", "pool_logic.rs", "self.recycled = last;", "", "pool::keeps_blocks_apart"),
    ("avl", "standalone.rs", "*link(y, o) = *link(z, d);", "*link(y, o) = *link(z, o);", "repair_any_node"),
    ("avl", "standalone.rs", "nr != prior", "nr > prior", "repair_any_node"),
    ("avl", "standalone.rs", "(parent, changed && unsafe { repair(slot) })", "(parent, changed)", "delete_from_any_tree"),
    ("mb", "lib.rs", "*word = pack(p);", "*word = pack(Pending { class: 0, ..p });", "multibyte::read_character"),
    ("mb", "lib.rs", "*word = 0;\n    if !dst", "if !dst", "multibyte::read_character"),
    ("mb", "uchar.rs", "*w = lo;", "", "multibyte::read_utf16"),
    ("quad", "soft.rs", "BIAS + 62 - shift as i32", "BIAS + 63 - shift as i32", "from_integer"),
    ("quad", "soft.rs", "negative && whole == limit", "negative && whole > limit", "to_integer"),
    ("quad", "soft.rs", "x.is_infinite() && y.is_infinite() && x.0 != y.0", "x.is_infinite() && y.is_infinite() && x.0 == y.0",
     "add_special"),
    ("quad", "soft.rs", "round_pack(self.sign(), e - BIAS + bias, m", "round_pack(self.sign(), e - BIAS + bias + 1, m", "to_double"),
    ("quad", "soft.rs", "if v.sign() { -magnitude }", "if v.sign() { magnitude }", "compare"),
    ("regex", "buffer.rs", "if need <= self.cap {", "if need <= self.cap + 1 {", "buffer::grow_a_block"),
    ("regex", "buffer.rs", "cap * size_of::<T>()", "cap", "buffer::grow_from_nothing"),
    ("regex", "buffer.rs", "if self.cap != 0 {", "if self.len != 0 {", "buffer::shrink"),
    ("regex", "buffer.rs", "self.data = NonNull::new(data.cast()).ok_or(SPACE)?;\n        self.cap = cap;",
     "self.cap = cap;\n        self.data = NonNull::new(data.cast()).ok_or(SPACE)?;", "buffer::grow_a_block"),
    ("search", "standalone.rs", "(*next).prev = item;", "", "queue_links"),
    ("search", "standalone.rs", "unsafe { target.write(e) };", "", "table_grows"),
    ("search", "standalone.rs", "unsafe { n.write(next) };", "", "linear_search"),
    ("wait", "queue.rs", "Links { prev: last, next", "Links { prev: core::ptr::null_mut(), next", "queue_keeps_the_order"),
    ("wait", "queue.rs", "set_prev(next, prev,", "set_prev(next, node,", "queue_keeps_the_order"),
]


def command(kani, tree, target, harness):
    env = {**os.environ, "PATH": f"{kani}/bin:{os.environ['PATH']}", "CARGO_TARGET_DIR": str(target)}
    module, _, name = harness.rpartition("::")
    path = "::".join(filter(None, (module, "bounded", name)))
    run = subprocess.run([f"{kani}/bin/cargo-kani", "kani", "-Z", "stubbing", "-Z", "unstable-options",
                          "--ignore-global-asm", "--exact", "--harness", path],
                         cwd=tree, env=env, text=True, capture_output=True)
    return run.returncode, run.stdout + run.stderr


def crate(place, crates, unit, vstd):
    place.mkdir(parents=True, exist_ok=True)
    (place / "Cargo.toml").write_text(f"""[package]
name = "{place.name}"
version = "0.0.0"
edition = "2024"
[lib]
path = "{crates}/velc-{unit}/src/standalone.rs"
[dependencies]
vstd = {{ path = "{vstd}", default-features = false }}
[lints.rust]
unexpected_cfgs = "allow"
[workspace]
""")


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--kani", required=True, type=pathlib.Path)
    cli.add_argument("--vstd", required=True, type=pathlib.Path)
    cli.add_argument("--out", required=True, type=pathlib.Path)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--long", action="store_true", help="run the harnesses in LONG")
    cli.add_argument("harnesses", nargs="*", help="UNIT::NAME or UNIT::MODULE::NAME")
    args = cli.parse_args()
    kani, vstd, out = args.kani.resolve(), args.vstd.resolve(), args.out.resolve()
    version = subprocess.run([f"{kani}/bin/cargo-kani", "--version"], text=True, capture_output=True).stdout
    if VERSION not in version:
        raise SystemExit(f"Kani {VERSION} is needed, not {version.strip()}")
    chosen = LONG if args.long else HARNESSES
    names = args.harnesses or [f"{u}::{h}" for u, hs in chosen.items() for h in hs.split()]

    def good(name):
        unit, harness = name.split("::", 1)
        place = out / name.replace("::", "-")
        crate(place, ROOT / "crates", unit, vstd)
        code, log = command(kani, place, out / "target", harness)
        (place / "log").write_text(log)
        done = "Complete - 1 successfully verified harnesses, 0 failures, 1 total." in log
        return name, None if code == 0 and done else log[-1500:]

    def wrong(at):
        unit, file, right, bad, harness = row = ROWS[at]
        place = out / f"wrong{at}"
        shutil.rmtree(place, ignore_errors=True)
        for part in ("crates", "verification/bounded"):
            shutil.copytree(ROOT / part, place / part)
        source = place / f"crates/velc-{unit}/src/{file}"
        text = source.read_text()
        if text.count(right) != 1:
            return row, f"stale row: text occurs {text.count(right)} times"
        source.write_text(text.replace(right, bad))
        crate(place, place / "crates", unit, vstd)
        code, log = command(kani, place, out / "target", harness)
        failed = re.search(r"Status: FAILURE", log) and "0 successfully verified harnesses, 1 failures" in log
        return row, None if code and failed else "accepted or not compiled: " + log[-800:]

    bad = 0
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        checks = [pool.submit(good, n) for n in names]
        checks += [] if args.harnesses or args.long else [pool.submit(wrong, i) for i in range(len(ROWS))]
        for check in checks:
            what, problem = check.result()
            bad += bool(problem)
            if problem:
                print(f"FAIL {what}: {problem}")
    print(f"{len(names)} harnesses, {len(checks) - len(names)} wrong versions, {bad} failed")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
