#!/usr/bin/env python3
"""Check executable projections of trusted Verus contracts on the shipped bodies."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
import os
import platform
import re
import shutil
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent.parent))
import alloc_mapping
import base_io
import errno_frame
import bounded
import lock_word_values
import mem_probe
import mem_scalar
import mem_wide
import owners
import stdio_vectors

# Each row binds the complete clauses to the generated Rust assertion. An
# edit to either clause needs a fresh review of the fixture and projection.
# The control must fail its named property, not compilation or loop unwinding.
BUFFER_COPY_REQUIRES = (
    "requires\n"
    "        source.holds(from as *mut u8, from@.addr as int, from@.addr + n),\n"
    "        source.filled(from@.addr as int, from@.addr + n),\n"
    "        old(target).holds(to, to@.addr as int, to@.addr + n),\n"
    "    ensures\n"
    "        final(target).stored(*old(target), to@.addr as int, to@.addr + n),\n"
)
ROWS = {
    ("velc-base", "caller", "slice_of"): (
        "requires n <= isize::MAX, aligned(at as *mut u8), holds(*cells, at as *mut u8, n as int), valued(*cells, n as int),\n"
        "    ensures r.len() == n, forall|i: int| 0 <= i < n ==> #[trigger] r@[i] == cells.map[i].value(),",
        "r.len() == N && r == bytes",
        "unsafe { slice::from_raw_parts(at, n) }", "unsafe { slice::from_raw_parts(at, n.saturating_sub(1)) }"),
    ("velc-base", "caller", "copy"): (
        "requires k + from.len() <= n, holds(*old(cells), to, n),\n"
        "    ensures\n"
        "        holds(*final(cells), to, n),\n"
        "        forall|i: int| 0 <= i < n ==> (#[trigger] final(cells).map[i]).opt_value()\n"
        "            == if k <= i < k + from.len() { MemContents::Init(from@[i - k]) } else { old(cells).map[i].opt_value() },\n"
        "    opens_invariants none\n    no_unwind",
        "to[i] == if (k..k + len).contains(&i) { from[i - k] } else { old[i] }",
        "ptr::copy_nonoverlapping(from.as_ptr(), to.add(k), from.len())",
        "ptr::copy_nonoverlapping(from.as_ptr(), to.add(k), from.len().saturating_sub(1))"),
    ("velc-base", "caller", "array"): (
        "requires self.all().len() == N, N > 0,\n"
        "            forall|i: int| 0 <= i < N ==> (#[trigger] self.all()[i]).is_init(),\n"
        "        ensures forall|i: int| 0 <= i < N ==> #[trigger] r@[i] == self.all()[i].value(),",
        "*r == old", "unsafe { &mut *self.data.cast() }",
        "unsafe { self.data.write(core::mem::zeroed()); &mut *self.data.cast() }"),
    ("velc-base", "caller", "over"): (
        "ensures r.all().len() == old(data).len(),", "r.len() == n",
        "let n = data.len();\n        Self { data:", "let n = data.len().saturating_sub(1);\n        Self { data:"),
    ("velc-base", "caller", "first"): (
        "requires k <= self.rest().len(),\n        ensures r@ == self.rest().take(k as int),",
        "r == &bytes[skip..skip + k]", "slice::from_raw_parts(self.at, k)",
        "slice::from_raw_parts(self.at, k.saturating_sub(1))"),
    ("velc-base", "caller", "slice"): (
        "ensures r@ == self.rest(), r.len() < isize::MAX,",
        "r == &bytes[skip..N - 1] && r.len() < isize::MAX as usize",
        "CStr::from_ptr(self.at.cast()).to_bytes()", "CStr::from_ptr(self.at.cast()).to_bytes().get(..0).unwrap()"),
    ("velc-base", "caller", "cells_of"): (
        "ensures\n"
        "        aligned(r.0 as *mut u8), holds(*r.1@, r.0 as *mut u8, s.len() as int), valued(*r.1@, s.len() as int),\n"
        "        forall|i: int| 0 <= i < s.len() ==> (#[trigger] r.1@.map[i]).value() == s@[i],\n"
        "    opens_invariants none\n    no_unwind",
        "!p.is_null() && r == bytes", "(s.as_ptr(), Tracked::assume_new())",
        "(if s.is_empty() { core::ptr::null() } else { s.as_ptr() }, Tracked::assume_new())"),
    ("velc-base", "environment", "read_byte"): (
        "requires s.at()==p,idx<s.bytes().len(),s.bytes().len()<=isize::MAX\n"
        "    ensures r==s.bytes()[idx as int]",
        "r == text[idx]", "p.add(idx).read_volatile()", "p.add(idx).read_volatile() ^ 1"),
    ("velc-base", "environment", "record"): (
        "requires v.at()==base, valid(v.env()), idx<=v.env().len()\n"
        "    ensures idx==v.env().len() ==> p as usize==0,\n"
        "            idx<v.env().len() ==> p==v.env()[idx as int].0",
        "if idx == N - 1 { p.is_null() } else { p == vector[idx] }",
        "unsafe { base.add(idx).read() }", "unsafe { base.read() }"),
    ("velc-base", "auxv", "present"): (
        "requires slots.at()==p, i<slots.bits().len(), (i+1)*8<=isize::MAX\n"
        "    ensures b==slots.bits()[i as int]",
        "b == (i != N - 1)", "!p.add(i).read().is_null()", "p.add(i).read().is_null()"),
    ("velc-base", "auxv", "read_pair"): (
        "requires pairs.at()==base, i<pairs.words().len(), (i+1)*16<=isize::MAX\n"
        "    ensures r.0==pairs.words()[i as int].0, r.0!=0 ==> r.1==pairs.words()[i as int].1",
        "r.0 == tags[i] && (r.0 == 0 || r.1 == values[i])", "(key,val)", "(key,val^1)"),
    ("velc-mem", "compare", "odd16"): (
        "requires c.compares(), p + 16 <= c.n\n"
        "    ensures forall |j: u16| j < 16 ==> (#[trigger] eq(c, p + j) == ((x >> j) & 1 == 0))",
        "a[frame] == a_before[frame] && b[frame] == b_before[frame] && "
        "(x >> j & 1 == 0) == (same || a_before[p + j] == b_before[p + j])",
        "unsafe { raw::odd16(c.dst.add(p), c.src.add(p)) }", "unsafe { raw::odd16(c.dst.add(p), c.src.add(p)) ^ 1 }"),
    ("velc-mem", "compare", "ymm_masks"): (
        "requires c.compares(), p + 64 <= c.n, supported(1)\n"
        "    ensures forall |j: u32| j < 32 ==> (#[trigger] eq(c, p + j) == ((r.0 >> j) & 1 == 1)),\n"
        "        forall |j: u32| j < 32 ==> (#[trigger] eq(c, p + 32 + j) == ((r.1 >> j) & 1 == 1)),",
        "a[frame] == a_before[frame] && b[frame] == b_before[frame] && "
        "(r.0 >> j & 1 == 1) == (same || a_before[p + j] == b_before[p + j]) && "
        "(r.1 >> j & 1 == 1) == (same || a_before[p + 32 + j] == b_before[p + 32 + j])",
        "unsafe { raw::ymm_same64(c.dst.add(p), c.src.add(p)) }",
        "unsafe { let (lo, hi) = raw::ymm_same64(c.dst.add(p), c.src.add(p)); (hi, lo) }"),
    **mem_scalar.ROWS,
    **mem_wide.ROWS,
    **mem_probe.ROWS,
    ("velc-mem", "lib", "remembered"): (
        "ensures r == 255 || (r <= 2 && supported(r))", "r == 255 || (r <= 2 && r <= maximum)",
        "raw::LEVEL.load(core::sync::atomic::Ordering::Relaxed)",
        "raw::LEVEL.load(core::sync::atomic::Ordering::Relaxed) ^ 4"),
    ("velc-mem", "lib", "remember"): (
        "requires level <= 2, supported(level)", "r == level",
        "raw::LEVEL.store(level, core::sync::atomic::Ordering::Relaxed)", "let _ = level;"),
    ("velc-stdio", "buffer", "copy"): (
        BUFFER_COPY_REQUIRES + "        forall|a: int| to@.addr <= a < to@.addr + n ==>\n"
        "            (#[trigger] final(target).at[a]).opt_value()\n"
        "                == MemContents::Init(source.at[a - to@.addr + from@.addr].value()),\n"
        "    opens_invariants none\n    no_unwind",
        "(to[i] == if (k..k + n).contains(&i) { from_before[j + i - k] } else { old[i] }) && from == from_before",
        "ptr::copy_nonoverlapping(from, to, n)", "ptr::copy_nonoverlapping(from, to, n.saturating_sub(1))"),
    ("velc-stdio", "buffer", "copy_within"): (
        BUFFER_COPY_REQUIRES + "        final(target).filled(to@.addr as int, to@.addr + n),\n"
        "        final(target).text(to@.addr as int, to@.addr + n) == source.text(from@.addr as int, from@.addr + n),\n"
        "    opens_invariants none\n    no_unwind",
        "to[i] == if (k..k + n).contains(&i) { old[j + i - k] } else { old[i] }",
        "ptr::copy(from, to, n)", "ptr::copy(from, to, n.saturating_sub(1))"),
    ("velc-stdio", "buffer", "zero"): (
        "requires old(target).holds(to, to@.addr as int, to@.addr + n),\n"
        "    ensures\n"
        "        final(target).stored(*old(target), to@.addr as int, to@.addr + n),\n"
        "        final(target).filled(to@.addr as int, to@.addr + n),\n"
        "        forall|a: int| to@.addr <= a < to@.addr + n ==> (#[trigger] final(target).at[a]).value() == 0,\n"
        "    opens_invariants none\n    no_unwind",
        "to[i] == if (k..k + n).contains(&i) { 0 } else { old[i] }",
        "to.write_bytes(0, n)", "to.write_bytes(1, n)"),
    ("velc-stdio", "buffer", "lent"): (
        "requires\n        p@.addr != 0,\n"
        "        bytes.holds(p as *mut u8, p@.addr as int, p@.addr + n),\n"
        "        bytes.filled(p@.addr as int, p@.addr + n),\n"
        "    ensures r@ == bytes.text(p@.addr as int, p@.addr + n),\n"
        "    opens_invariants none\n    no_unwind",
        "r == &before[k..k + n] && bytes == before",
        "slice::from_raw_parts(p, n)", "slice::from_raw_parts(p, n.saturating_sub(1))"),
    ("velc-stdio", "sink", "set_bytes"): (
        "requires holds(*old(cells),at,k+n),\n    ensures\n"
        "        holds(*final(cells),at,k+n),\n"
        "        forall |i:int| 0<=i<k+n ==> (#[trigger] final(cells).map[i]).opt_value()\n"
        "            ==if k<=i {MemContents::Init(b)} else {old(cells).map[i].opt_value()},\n"
        "    opens_invariants none\n    no_unwind",
        "to[i] == if (k..k + n).contains(&i) { value } else { old[i] }",
        "ptr::write_bytes(at.add(k),b,n)", "ptr::write_bytes(at.add(k),b^1,n)"),
    ("velc-stdio", "sink", "whole"): (
        "ensures\n        good(r.1@),r.1@.at==r.0,r.1@.cap==old(data).len(),r.1@.size==old(data).len(),r.1@.next==0,",
        "r == base && data[i] == before[i]",
        "data.as_mut_ptr()", "data.as_mut_ptr().wrapping_add(1)"),
    ("velc-stdio", "sink", "broken"): (
        "", "r == failed", "f.file().failed()", "!f.file().failed()"),
    ("velc-stdio", "sink", "started"): (
        "", "r == writing", "f.file().writes()", "!f.file().writes()"),
    ("velc-stdio", "sink", "last_error"): (
        "", "r == error", "*__errno_location()", "*__errno_location() ^ 1"),
    ("velc-stdio", "reads", "buffer"): (
        "ensures r@ == old(self)@, final(self)@ == final(r)@,\n        opens_invariants none\n        no_unwind",
        "loan == before && changed == after", "unsafe { self.0.buffer() }",
        "unsafe { let buf = self.0.buffer(); buf.unbuffered(); buf }"),
    ("velc-stdio", "reads", "start"): (
        "", "r && file.writes()", "streams::to_write(self.0)", "!streams::to_write(self.0)"),
    ("velc-stdio", "reads", "refuse"): (
        "ensures r == -1,", "r == -1", "streams::refuse(self.0, e)", "streams::refuse(self.0, e) + 1"),
    ("velc-base", "errno", "load"): (
        "requires _mine.at() == at,", "r == before", "at.read()", "at.read() ^ 1"),
    errno_frame.STORE: (
        "requires _mine.at() == at,\n    ensures written@ == code,\n    opens_invariants none",
        "words[1] == code", "at.write(code)", "at.write(code ^ 1)"),
    ("velc-base", "alone", "new"): (
        "", "r == value", "UnsafeCell::new(value)", "UnsafeCell::new(unsafe { core::mem::zeroed() })"),
    ("velc-base", "alone", "get"): (
        "", "r == before", "*self.0.get()", "core::mem::zeroed()"),
    ("velc-base", "alone", "set"): (
        "", "r == value", "*self.0.get() = value", "let _ = value;"),
    ("velc-stdio", "arguments", "error_text"): (
        "ensures lendable(r as *mut u8,1),", "r.addr() > 0 && r.addr() < usize::MAX",
        "unsafe{strerror(*__errno_location())}", "unsafe{let _=strerror(*__errno_location());core::ptr::null()}"),
    **owners.ROWS,
    **lock_word_values.ROWS,
    **stdio_vectors.ROWS,
    **alloc_mapping.ROWS,
    **base_io.ROWS,
}
BRIDGES = {**base_io.ROWS, **alloc_mapping.ROWS}
# Only the ISA-specific assembly callees are modeled. A change to a whole
# routine (including operand constraints) requires review of its model.
X86_MASKS = {
    "odd16": "43f132157dba57333d561e26ad8502ec431812725e7ce448eac9a343e3346cf0",
    "ymm_same64": "ad30aba477ae539fa57c2cee3486d6aeb6c31dc02085b7972bd48a75f2a2e953",
}
# A memory control independent of the value assertion for read_pair.
AT_NULL = ("velc-base", "auxv", "read_pair")
AT_NULL_READ = "let val=if key==0 { 0 } else { unsafe { at.add(1).read() } };"
CSTR = ("velc-base", "caller", "slice")
CSTR_FIXTURE = HERE / "base_caller_native.rs"
CALLOC = ("velc-search", "table", "zeroed")
CALLOC_LOOP = "for i in 0..n {"
# The whole() clause refers to its erased Places, not a concrete input pointer.
WHOLE = ("velc-stdio", "sink", "whole")
CLOBBER = {
    **owners.CLOBBER,
    **mem_scalar.CLOBBER,
    **mem_wide.CLOBBER,
    ("velc-mem", "compare", "odd16"):
        "unsafe { let at = c.dst.add(p); at.write(at.read() ^ 1); raw::odd16(at, c.src.add(p)) }",
    ("velc-mem", "compare", "ymm_masks"):
        "unsafe { let at = c.dst.add(p); at.write(at.read() ^ 1); raw::ymm_same64(at, c.src.add(p)) }",
    errno_frame.STORE: "{ at.write(code); at.add(1).write(at.add(1).read() ^ 1); }",
    WHOLE: "{ if data.len() >= 2 { data.swap(0, 1); } data.as_mut_ptr() }",
    ("velc-stdio", "buffer", "copy"):
        "{ if n != 0 { from.cast_mut().write(from.read() ^ 1); } ptr::copy_nonoverlapping(from, to, n) }",
    ("velc-stdio", "buffer", "lent"):
        "{ if n != 0 { p.cast_mut().write(p.read() ^ 1); } slice::from_raw_parts(p, n) }",
}
MEM_SCALAR = set(mem_scalar.ROWS) | {("velc-mem", "lib", leaf) for leaf in ("remember", "remembered")}
SPEC_HELPERS = {
    ("velc-base", "caller"): ("width place holds valued aligned within ends all rest lendable",
                              "5c8a0b73ce0e49ad31229276df769b1a0110cb72809e966bb9fb8e45efc4e6ab"),
    ("velc-base", "environment"): ("c_string valid at env bytes", "54e2ca89b5d617e55d40425a69a5847ea7f853015a94388c87f78ff3da1dcd75"),
    ("velc-base", "auxv"): ("valid env_ok at bits words", "ceddfb6f93be6669e3dcd2e25f090c07a45f14bde847b956d55e40926514fc99"),
    ("velc-base", "errno"): ("at", "d1f8757d7a6274683da92f9f2c1c64cc3462f66d0e7e5ae64a5aba18d1266ab2"),
    ("velc-base", "words"): ("errno_field terminated tls_offset record_errno", "2897d895f46368e0facbe4f4b1088bd7183fd9957872a8594a3707c7f606711e"),
    ("velc-mem", "compare"): ("eq odd_bits absent hit", "5e5a85fad06cb106900bbdcf738dfd3182835fbc421e106015738fbfd4d0bd28"),
    ("velc-ffi", "lanes"): ("byte_mark", "99e3377c9c90182a25968d14276e8be7ffb36855748aeaba90d57c15e5069975"),
    ("velc-ffi", "lanes_x86_64"): ("byte_mark", "c37048a2e8f110a62d3e5498110b4f4a148528524a1e2350e8e1108692ea124c"),
    ("velc-mem", "lib"): ("compares reads image d s supported avx2 avx512 processor",
                          "6d4c7de7626237caa6ee50e6820c6b026146fbf354f218898aa7b3e92e485d04"),
    ("velc-ffi", "key_read"): ("image readable key_reads key_value", mem_probe.WITNESS_SPEC_SHA),
    ("velc-stdio", "buffer"): ("reachable holds filled stored text there",
                              "1d03d64430d8273f650be2e3212010bea90d6b17faae36d971f17465ec9743ce"),
    ("velc-stdio", "reads"): ("view", "641764978959f38832159d8860baec70accafe287ea4380e09703b5e76621f96"),
    ("velc-stdio", "sink"): ("good", "426c133bacf3e69c5eff85dc4eb701a925b7baad938d8791d3fdf02c18faf658"),
    **owners.HELPERS,
    ("velc-lock", "word"): ("gives gets changed value id log noted past relaxed",
                            "b2ae535db997ad39d2a72622ccde4735d44a9eb86535a8e341e06185722cd8b2"),
    ("velc-lock", "view"): ("sequence_start sequence_at sequence publication transferred found recalls_at",
                            "ae1889971234687f7936ded9b13dc2042e95cddcc1a40ced5176e0a60c7a752d"),
    ("velc-lock", "vm"): ("names", "301df7331baf25b1745cd92e2b082d313ba4e7a683d69e0c871b5172bc98a728"),
    ("velc-alloc", "memory"): ("provenance has byte whole zero sound is base len", "37fe58f29e73d789fa60284639cf6afefc27e02c8dbf747f9850b40af2565d77"),
    ("velc-alloc", "block"): ("valid header capacity start byte", "bbc8888307f5bf425928e5737a7f2dff5d33e86165d7c88efb6c7cf844e6e3da"),
    ("velc-alloc", "pool"): ("serves", "9c673ab38452954b8efbc9a0c63537f2f4c55abd26caf5e44092eaaebebc2909"),
}
SUITES = {"core": ("velc-base", "velc-mem"), "stdio": ("velc-stdio",),
          "owners": ("velc-search", "velc-alloc", "velc-lock")}
STANDALONE = {"velc-stdio": ("velc-base", "velc-lock"), "velc-search": ("velc-base",)}


def source(root, unit, module):
    return root / "crates" / unit / "src" / f"{module}.rs"


def declaration(text, row):
    unit, _, leaf = row
    arch = None
    if unit == "velc-mem":
        arch = "x86_64" if leaf in ("odd16", "ymm_masks") else mem_wide.ARCH.get(leaf)
        if leaf == "odd16_arm":
            leaf = "odd16"
    cfg = f'#[cfg(target_arch = "{arch}")]\n' if arch else ""
    if row in mem_probe.PROJECTIONS:
        arch_prefix = r'#\[cfg\(target_arch = "aarch64"\)\]\n' if leaf == "group_absent" else ""
        marker = arch_prefix + r"#\[inline\(always\)\]\n"
    else:
        marker = r"pub " if row in base_io.PROJECTIONS else r"#\[verifier::external_body\]\n(?: *#\[[^\n]+\]\n)*"
    pattern = rf"(?ms)^{re.escape(cfg)}( *){marker}" + (
               rf" *[^\n]*\bfn {leaf}\b(?:(?!\b(?:requires|ensures)\b)[^{{])*"
               r"(?:\b((?:requires|ensures)\b.*?)\n\1)?\{")
    matches = list(re.finditer(pattern, text))
    return matches[0] if len(matches) == 1 else None


def fixture(unit, module):
    return HERE / f"{unit.removeprefix('velc-')}_{module}.rs"


def property_name(row, contract):
    if row in (WHOLE, ("velc-lock", "vm", "words")) or row in alloc_mapping.ROWS or row in base_io.EFFECTS:
        return "effect"
    return "ensures" if re.search(r"\bensures\b", contract) else "effect"


def instrument(unit, module, text, native=False):
    for row, (contract, predicate, _, _) in ROWS.items():
        crate, file, leaf = row
        if (crate, file) != (unit, module) or (row == CSTR) != native:
            continue
        marker = f"ensures!({leaf});"
        if text.count(marker) != 1:
            raise SystemExit(f"{unit}/{module}::{leaf}: expected exactly one assertion site")
        assertion = "assert!" if native else "kani::assert"
        text = text.replace(marker, f'{assertion}({predicate}, "{leaf} {property_name(row, contract)}");')
    if "ensures!(" in text:
        raise SystemExit(f"{unit}/{module}: unknown assertion site")
    return text


def spec_digest(text, names):
    declarations = []
    for name in names.split():
        matches = list(re.finditer(rf"(?m)^ *[^\n]*\bspec fn {name}\b", text))
        if not matches:
            raise SystemExit(f"Missing spec helper: {name}")
        for match in matches:
            end = re.search(r"[;{]", text[match.end():])
            at = match.end() + end.start()
            tail = bounded.closed(text, at) if text[at] == "{" else ";"
            declarations.append(text[match.start():at] + tail)
    return sha256("\n".join(declarations).encode()).hexdigest()


def raw_mask(text, leaf, digest):
    bodies = re.findall(rf"(?ms)^pub\([^\n)]+\) (?:unsafe )?fn {leaf}\b[^{{\n]*\{{.*?^\}}", text)
    if len(bodies) != 1 or sha256(bodies[0].encode()).hexdigest() != digest:
        raise SystemExit(f"{leaf}: assembly model needs review")
    return bodies[0]


def raw_template(text, name, digest):
    templates = re.findall(rf"(?ms)^macro_rules! {name} \{{.*?^\}}", text)
    if len(templates) != 1 or sha256(templates[0].encode()).hexdigest() != digest:
        raise SystemExit(f"{name}: assembly model needs review")
    return templates[0]


def compare():
    for (unit, module), (names, expected) in SPEC_HELPERS.items():
        text = source(bounded.ROOT, unit, module).read_text()
        if spec_digest(text, names) != expected:
            raise SystemExit(f"{unit}/{module}: projected spec helpers changed")
    raw = source(bounded.ROOT, "velc-mem", "raw").read_text()
    for leaf, digest in X86_MASKS.items():
        raw_mask(raw, leaf, digest)
    for module, masks in mem_wide.RAW_SHA.items():
        text = source(bounded.ROOT, "velc-mem", module).read_text()
        for leaf, digest in masks.items():
            raw_mask(text, leaf, digest)
    for module in mem_scalar.RAW_SHA:
        mem_scalar.raw_parts(source(bounded.ROOT, "velc-mem", module).read_text(), module)
    for (unit, module, leaf), digest in mem_probe.RAW_SHA.items():
        raw_mask(source(bounded.ROOT, unit, module).read_text(), leaf, digest)
    for (unit, module, name), digest in mem_probe.TEMPLATE_SHA.items():
        raw_template(source(bounded.ROOT, unit, module).read_text(), name, digest)
    for module, leaf in base_io.NATIVE:
        base_io.pinned_body(source(bounded.ROOT, "velc-base", module).read_text(), module, leaf, bounded.closed)
    for (unit, module, leaf), (expected, _, old, _) in ROWS.items():
        file = source(bounded.ROOT, unit, module)
        text = file.read_text()
        row = (unit, module, leaf)
        original = declaration(text, row)
        if row not in MEM_SCALAR and sum(unit in units for units in SUITES.values()) != 1:
            raise SystemExit(f"{unit}: expected exactly one suite")
        trusted_projection = row in (base_io.PROJECTIONS.keys() | mem_probe.PROJECTIONS) and original and re.search(
            r"#\[verifier::external_body\](?:\s*#\[[^\n]+\])*\s*$", text[:original.start()])
        if not original or trusted_projection or (original[2] or "") != expected or bounded.closed(text, original.end() - 1).count(old) != 1:
            raise SystemExit(f"{unit}/{module}::{leaf}: Verus requires/ensures or control changed")
        if row == errno_frame.STORE:
            errno_frame.stage(text, bounded.closed(text, original.end() - 1))
        if row in alloc_mapping.ROWS and leaf in alloc_mapping.SITES:
            alloc_mapping.stage(bounded.closed(text, original.end() - 1), leaf)
        if original[2]:
            start, end = original.span(2)
            clause = "ensures" if re.search(r"\bensures\b", expected) else "requires"
            changed = text[:start] + expected.replace(clause, clause + " false,", 1) + text[end:]
        else:
            start = original.end() - 1
            changed = text[:start] + f"\n{original[1]}    ensures false,\n{original[1]}" + text[start:]
        found = declaration(changed, row)
        if found is not None and (found[2] or "") == expected:
            raise SystemExit(f"{unit}/{module}::{leaf}: contract drift control was accepted")
    if source(bounded.ROOT, *AT_NULL[:2]).read_text().count(AT_NULL_READ) != 1:
        raise SystemExit("read_pair: the uninitialized-load control changed")
    if fixture(*CALLOC[:2]).read_text().count(CALLOC_LOOP) != 1:
        raise SystemExit("zeroed: short calloc model control changed")
    for unit, module in {(unit, module) for unit, module, _ in ROWS}:
        instrument(unit, module, fixture(unit, module).read_text())
    instrument(*CSTR[:2], CSTR_FIXTURE.read_text(), native=True)


def model_probe(place, row, x86, wrong):
    flip = " ^ 1" if wrong else ""
    if row[1] == "lib":
        leaf, args = ("cpuid", "leaf") if row[2] == "identify" else ("xcr0", "")
        target = ("velc-mem", "raw", leaf)
        call = f"super::trusted::probe_model::{leaf}({args})"
        body = f"{{ let (a, b, c) = {call}; (a ^ 1, b ^ 1, c ^ 1) }}" if wrong and leaf == "cpuid" else f"{{ {call}{flip} }}"
        file = source(place, *target[:2])
        text = file.read_text()
        original = raw_mask(text, target[2], mem_probe.RAW_SHA[target])
        file.write_text(text.replace(original, original.partition("{")[0] + body))
    else:
        if x86:
            target = ("velc-ffi", "lanes_x86_64", "key_mask_body")
            rule = "($p:ident, $key:ident, $zero:ident)"
            bits, zero = 1, "$zero"
        else:
            target = ("velc-mem", "raw_aarch64", "mask_key_bytes")
            rule = "($p:expr, $key:expr)"
            bits, zero = 4, "false"
        file = source(place, *target[:2])
        text = file.read_text()
        original = raw_template(text, target[2], mem_probe.TEMPLATE_SHA[target])
        body = f"{{ {rule} => {{ $crate::probe_model::marks::<{bits}, {zero}>($p, $key){flip} }}; }}"
        file.write_text(text.replace(original, original.partition("{")[0] + body))


def run(row, control, kani, vstd, out):
    unit, module, leaf = row
    contract, _, old, bad = ROWS[row]
    reasons = {f"{leaf} {property_name(row, contract)}"}
    if control == "clobber":
        bad = CLOBBER[row]
    if row == errno_frame.STORE:
        reasons = {{"clobber": "store neighbors unchanged", "frame-wrong": "store frame advanced once",
                    "receipt-wrong": "store frame records operand"}.get(control, "store ensures")}
    if control == "uninit":
        old, bad = AT_NULL_READ, "let val=unsafe { at.add(1).read() };"
        message = "Undefined Behavior: Reading from an uninitialized pointer of type"
        reasons = {f"{message} `*const usize`", f"{message} `usize`"}
    name = f"{unit}-{module}-{leaf}" + (f"-{control}" if control else "")
    place = out / name
    shutil.rmtree(place, ignore_errors=True)
    for part in ("crates", "verification/bounded"):
        shutil.copytree(bounded.ROOT / part, place / part)
    file = source(place, unit, module)
    trial = fixture(unit, module)
    copied = place / trial.relative_to(bounded.ROOT)
    harness = instrument(unit, module, trial.read_text())
    if row == CALLOC and control == "model-wrong":
        harness = harness.replace(CALLOC_LOOP, "for i in 0..n.saturating_sub(1) {")
    data = file.read_text()
    if row == errno_frame.STORE:
        body = bounded.closed(data, declaration(data, row).end() - 1)
        if control in ("wrong", "clobber"):
            body = body.replace(old, bad)
        harness += errno_frame.stage(data, body, control)
    elif (unit, module) == errno_frame.STORE[:2]:
        # Other harnesses in this module still compile the shared fixture.
        harness += errno_frame.stage(data, bounded.closed(data, declaration(data, errno_frame.STORE).end() - 1))
    copied.write_text(harness)
    body_control = control and control != "model-wrong" and row != errno_frame.STORE and not (control == "wrong" and row in mem_scalar.ROWS)
    stage_mapping = row in alloc_mapping.ROWS and leaf in alloc_mapping.SITES
    if body_control or stage_mapping:
        start = declaration(data, row).end() - 1
        body = bounded.closed(data, start)
        staged = alloc_mapping.stage(body, leaf, control == "model-wrong") if stage_mapping else body
        if body_control:
            staged = staged.replace(old, bad)
        data = data[:start] + staged + data[start + len(body):]
    if unit == "velc-alloc":
        with source(place, unit, "lib").open("a") as root:
            root.write('\n#[path = "../../../verification/bounded/trusted/alloc_model.rs"]\nmod alloc_model;\n')
    file.write_text(data + f'\n#[cfg(kani)]\n#[path = "../../../verification/bounded/trusted/{trial.name}"]\nmod trusted;\n')
    scope = "sleeping::proof::word" if (unit, module) == ("velc-lock", "word") else module
    if row in base_io.ROWS:
        base_io.prepare(place, row, control == "model-wrong", source, bounded.closed, platform.machine() == "x86_64")
        with source(place, unit, "lib").open("a") as root:
            root.write('\n#[path = "../../../verification/bounded/trusted/io_model.rs"]\nmod io_model;\n')
    if unit == "velc-mem":
        x86 = platform.machine() == "x86_64"
        raw = source(place, unit, "raw" if x86 else "raw_aarch64")
        # Kani rejects InlineAsm before applying stubs. Replace only the
        # digest-checked assembly callees in the staged source.
        if row in mem_probe.ROWS:
            model_probe(place, row, x86, control == "model-wrong")
        elif row in mem_scalar.ROWS:
            raw.write_text(mem_scalar.model(raw.read_text(), raw.stem, leaf if control == "wrong" else None))
        elif module == "compare":
            wide = row in mem_wide.ROWS
            masks = mem_wide.RAW_SHA[raw.stem] if wide else X86_MASKS
            model = "wide_masks" if wide else "x86_masks"
            modeled = raw.read_text()
            for mask, digest in masks.items():
                original = raw_mask(modeled, mask, digest)
                prefix = original.partition("{")[0]
                model_fn = "odd64" if mask == "zmm_odd64" else mask
                modeled = modeled.replace(original, prefix + f"{{ unsafe {{ mask_model::{model_fn}(a, b) }} }}")
            raw.write_text(modeled + f'\n#[path = "../../../verification/bounded/trusted/{model}.rs"]\nmod mask_model;\n')
        lanes = "lanes_x86_64" if x86 else "lanes"
        root = place / "mem.rs"
        root.write_text(f'#![no_std]\n#[path = "crates/velc-ffi/src/{lanes}.rs"]\nmod lanes;\n'
                        '#[path = "crates/velc-ffi/src/key_read.rs"]\nmod key_read;\n'
                        '#[path = "crates/velc-mem/src/lib.rs"]\nmod memory;\n'
                        '#[path = "verification/bounded/trusted/probe_model.rs"]\nmod probe_model;\n')
        bounded.package(place, place.name, root, {}, vstd, "[workspace]\n")
        scope = "memory" if module == "lib" else f"memory::{module}"
    elif unit in STANDALONE:
        below = {name.replace("-", "_"): out / "below" / name for name in STANDALONE[unit]}
        bounded.package(place, place.name, source(place, unit, "standalone"), below, vstd, "[workspace]\n")
        if module == "arguments":
            scope = "stdio::arguments"
    else:
        bounded.crate(place, place / "crates", unit, vstd)
    env = {**os.environ, "PATH": f"{kani}/bin:{os.environ['PATH']}", "CARGO_TARGET_DIR": str(out / "target")}
    cmd = [f"{kani}/bin/cargo-kani", "kani", "-Z", "unstable-options", "-Z", "uninit-checks", "-Z", "stubbing",
           "--ignore-global-asm", "--exact", "--harness", f"{scope}::trusted::check_{leaf}"]
    start = time.monotonic()
    result = subprocess.run(cmd, cwd=place, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    log = result.stdout
    (out / f"{name}.log").write_text(log)
    if control:
        failed = set(re.findall(r"^Failed Checks: (.+)$", log, re.M))
        passed = (result.returncode > 0 and bool(failed) and failed <= reasons
                  and "0 successfully verified harnesses, 1 failures, 1 total" in log)
    else:
        passed = result.returncode == 0 and "1 successfully verified harnesses, 0 failures, 1 total" in log
    print(f"{'PASS' if passed else 'FAIL'} {name}: {time.monotonic() - start:.1f}s", flush=True)
    if not passed:
        print(log[-4000:], flush=True)
    return passed


def native(kani, vstd, out, jobs, wrong):
    unit, module, leaf = CSTR
    name = "velc-base-caller-native-slice" + ("-wrong" if wrong else "")
    place = out / name
    shutil.rmtree(place, ignore_errors=True)
    place.mkdir(parents=True)
    # The leaf's file is self-contained apart from vstd. Native Rust never
    # sees the Kani crate or its stubs.
    text = source(bounded.ROOT, unit, module).read_text()
    _, _, old, bad = ROWS[CSTR]
    if wrong:
        text = text.replace(old, bad)
    (place / "caller.rs").write_text(text + '\n#[cfg(test)]\nmod trusted_native;\n')
    (place / "trusted_native.rs").write_text(instrument(unit, module, CSTR_FIXTURE.read_text(), native=True))
    bounded.package(place, name, place / "caller.rs", {}, vstd, "[workspace]\n")
    tools = kani / "toolchain" / "bin"
    env = {**os.environ, "RUSTC": str(tools / "rustc"), "CARGO_TARGET_DIR": str(out / "native-target")}
    cmd = [str(tools / "cargo"), "test", "--release", "--jobs", str(jobs), "--lib", "--", "--exact", "trusted_native::cstr_slice"]
    start = time.monotonic()
    run = subprocess.run(cmd, cwd=place, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    (out / f"{name}.log").write_text(run.stdout)
    if wrong:
        ok = run.returncode > 0 and "slice ensures" in run.stdout and "0 passed; 1 failed;" in run.stdout
    else:
        ok = run.returncode == 0 and "1 passed; 0 failed;" in run.stdout
    print(f"{'PASS' if ok else 'FAIL'} {name}: {time.monotonic() - start:.1f}s", flush=True)
    if not ok:
        print(run.stdout[-4000:], flush=True)
    return ok


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--kani", type=Path)
    cli.add_argument("--vstd", type=Path)
    cli.add_argument("--out", type=Path)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--suite", choices=(*SUITES, "mem-scalar", "mem-wide", "mem-probes", "bridges"), default="core")
    cli.add_argument("--contracts-only", action="store_true")
    args = cli.parse_args()
    compare()
    print(f"Matched {len(ROWS) - len(base_io.PROJECTIONS)} trusted body rows and "
          f"{len(base_io.PROJECTIONS)} effect projections; all requires/ensures drift controls refused", flush=True)
    if args.contracts_only:
        return 0
    if not all((args.kani, args.vstd, args.out)):
        cli.error("--kani, --vstd and --out are required for Kani runs")
    kani, vstd, out = (p.resolve() for p in (args.kani, args.vstd, args.out))
    version = subprocess.check_output([f"{kani}/bin/cargo-kani", "--version"], text=True).strip()
    if version != f"Kani Rust Verifier {bounded.VERSION} (cargo plugin)":
        raise SystemExit(f"Kani {bounded.VERSION} is required, not {version}")
    if args.suite in ("stdio", "owners"):
        base, lock = out / "below/velc-base", out / "below/velc-lock"
        bounded.package(base, "velc_base", source(bounded.ROOT, "velc-base", "lib"), {}, vstd)
        if args.suite == "stdio":
            bounded.package(lock, "velc_lock", source(bounded.ROOT, "velc-lock", "lib"), {"velc_base": base}, vstd)
    with ThreadPoolExecutor(args.jobs) as pool:
        arch = platform.machine()
        x86 = arch == "x86_64"
        if args.suite == "mem-scalar":
            rows = [row for row in ROWS if row in MEM_SCALAR and (x86 or row in mem_scalar.ROWS)]
        elif args.suite == "mem-wide":
            rows = [row for row in mem_wide.ROWS if mem_wide.ARCH.get(row[2], arch) == arch]
        elif args.suite == "mem-probes":
            rows = [row for row in mem_probe.ROWS if row[2] == "key_marks" or (row[1] == "lib") == x86]
        elif args.suite == "bridges":
            rows = list(BRIDGES)
        else:
            rows = [row for row in ROWS if row not in MEM_SCALAR and row not in mem_wide.ROWS and row not in mem_probe.ROWS
                    and row not in BRIDGES and row != CSTR and row[0] in SUITES[args.suite]
                    and (row[0] != "velc-mem" or x86)]
        checks = [pool.submit(run, row, control, kani, vstd, out) for control in ("", "wrong") for row in rows]
        checks += [pool.submit(run, row, "clobber", kani, vstd, out) for row in rows if row in CLOBBER]
        checks += [pool.submit(run, row, "model-wrong", kani, vstd, out) for row in rows if row in mem_probe.ROWS or row == CALLOC
                   or row in base_io.MODEL_CONTROLS or (row in alloc_mapping.ROWS and row[2] in alloc_mapping.SITES)]
        if args.suite == "core":
            checks.append(pool.submit(run, AT_NULL, "uninit", kani, vstd, out))
            checks += [pool.submit(run, errno_frame.STORE, control, kani, vstd, out)
                       for control in ("receipt-wrong", "frame-wrong")]
        ran = [check.result() for check in checks]
    if args.suite == "core":
        ran += [native(kani, vstd, out, args.jobs, wrong) for wrong in (False, True)]
    return not all(ran)


if __name__ == "__main__":
    sys.exit(main())
