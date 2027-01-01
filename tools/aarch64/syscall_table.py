#!/usr/bin/env python3
"""Print crates/velc-base/src/arch/aarch64_numbers.rs from a pinned musl tree."""
import pathlib
import re
import sys

HEADER = '''//! Generated from the two `bits/syscall.h.in` tables of pinned musl 1.2.6
//! (9fa28ece75d8a2191de7c5bb53bed224c5947417) by joining on the syscall name.
//! Regenerate with `tools/aarch64/syscall_table.py`; do not edit by hand.

use vstd::prelude::*;

verus! {
/// Native ABI numbers of the scalar identity queries.
pub open spec fn identity_number(op: usize) -> usize {
    match op {
        102 => 174usize, 104 => 176usize, 107 => 175usize, 108 => 177usize, 121 => 155usize,
        _ => usize::MAX,
    }
}

/// The logical operation id is the x86_64 number. `usize::MAX` means that
/// AArch64 Linux has no syscall of that name (see `legacy` in `syscall.rs`).
#[inline(always)]
pub const fn native(op: usize) -> (r: usize)
    ensures identity_number(op) != usize::MAX ==> r == identity_number(op),
{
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
    same = []
    for a in sorted(a for a, b, _ in rows if a == b):
        if same and same[-1][1] == a - 1:
            same[-1][1] = a
        else:
            same.append([a, a])
    same = [str(a) if a == b else f"{a}..={b}" for a, b in same]
    out += ["        " + "\n        | ".join(same) + " => op,\n"]
    out += ["        _ => usize::MAX,\n    }\n}\n}\n"]
    sys.stdout.write("".join(out))


if __name__ == "__main__":
    main()
