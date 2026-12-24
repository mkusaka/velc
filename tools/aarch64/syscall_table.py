#!/usr/bin/env python3
"""Print crates/velc-arch/src/aarch64_numbers.rs from a pinned musl tree."""
import pathlib
import re
import sys

HEADER = '''//! Generated from the two `bits/syscall.h.in` tables of pinned musl 1.2.6
//! (9fa28ece75d8a2191de7c5bb53bed224c5947417) by joining on the syscall name.
//! Regenerate with `tools/aarch64/syscall_table.py`; do not edit by hand.

/// The logical operation id is the x86_64 number. `usize::MAX` means that
/// AArch64 Linux has no syscall of that name (see `legacy` in `syscall.rs`).
#[inline(always)]
pub const fn native(op: usize) -> usize {
    match op {
'''


def table(root, arch):
    text = (root / "arch" / arch / "bits/syscall.h.in").read_text()
    return {n: int(v) for n, v in re.findall(r"#define __NR_(\w+)\s+(\d+)", text)}


def main():
    root = pathlib.Path(sys.argv[1])
    x86, arm = table(root, "x86_64"), table(root, "aarch64")
    rows = sorted((x86[n], arm[n], n) for n in x86 if n in arm)
    out = [HEADER]
    out += [f"        {a} => {b}, // {n}\n" for a, b, n in rows if a != b]
    same = [str(a) for a, b, _ in rows if a == b]
    out += ["        " + "\n        | ".join(same) + " => op,\n"]
    out += ["        _ => usize::MAX,\n    }\n}\n"]
    sys.stdout.write("".join(out))


if __name__ == "__main__":
    main()
