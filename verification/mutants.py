#!/usr/bin/env python3
"""Check that Verus rejects wrong versions of proven functions.

usage: mutants.py [--verus DIR] [--jobs N] [UNIT ...]

Each row names one executable expression in one function and a wrong
replacement. The row passes only if the source compiles and Verus reports a failed
proof inside the mutated function. Where the wrong version uses an owner twice, the
borrow checker has to refuse it in that function. The function is tried alone first, where
the right version has to pass; anything but a refusal there is followed by the whole crate as it is verified for a
release, which must refuse it in the same place and write no object. A row whose text
no longer occurs exactly once in its function is an error, so the table cannot go stale
unnoticed. This shows that a contract constrains the code at that point; it is
not evidence for code that has no row.

A row without a function and a correct text adds code to the file instead, which
uses what is trusted for something that is false. Verus has to refuse that code.
"""
import argparse
import collections
import concurrent.futures as futures
import contextlib
import json
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import threading

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / "tools"), str(ROOT / "tools/ledger")]
import ledger
from mutation_anchor import unique_anchor
from rust_text import block_end, mask
import crates  # noqa: E402

# unit, file in crates/velc-UNIT/src, function, correct text, wrong text.
# The unit core is crates/velc-ffi, and its file names start with the crate of
# the module. A name that starts with velc- is one of another crate that the unit
# includes. The unit velc-NAME is a crate that units import, with its shared folders.
MEM, STRING, SORT, PATH = "velc-mem/src/", "velc-string/src/", "velc-sort/src/", "velc-path/src/"
CRYPT = "velc-crypt/src/"
LOCK, VM = "sleeping.rs", "vm.rs"
ENTRY = "velc-base/src/contracts.rs"
EXTENT, PUT = "velc-ffi/src/extent.rs", "#[inline(always)]\nfn put<T>("
PUT16 = "/// Copy k bytes at index i, with windows of a constant width.\n"
QUIET = "/// Project the first-stop mask on the lanes present in both borrowed views.\n"
WORDS = "/// Pass over words up to the end of the 16-byte block of index i.\n"
# An empty share instead of the one with a debt.
NOTHING_OWED = "Tracked(no_share(inv.constant().lock.book))"
# Knowledge of one thread where every thread finds it.
EYES_IN_INVARIANT = """pub struct Any;
impl vstd::invariant::InvariantPredicate<int, Option<Eyes>> for Any {
    open spec fn inv(k: int, s: Option<Eyes>) -> bool { true }
}
proof fn found() { seen::everywhere::<vstd::invariant::AtomicInvariant<int, Option<Eyes>, Any>>(); }"""
# From a review: programs that proved something false with what is trusted.
FALSE = {name: (ROOT / f"verification/counterexamples/{name}.rs").read_text()
         for name in ("many_threads", "load_buffering", "plain_store", "late_load", "late_sleep")}
EYES_BESIDE_POINTERS = "tracked struct Kept { at: *mut u8, eyes: Eyes }\nproof fn kept() { seen::bare::<Kept>(); }"
TWO_WORDS = """(x: &AtomicU32, y: &AtomicU32, Tracked(p): Tracked<&mut proof::word::Permission>,
    Tracked(q): Tracked<&mut proof::word::Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires
        old(p).id() == unsigned::id(x), old(q).id() == unsigned::id(y), old(p).id() != old(q).id(), moored(*old(eyes)),
        old(eyes).sees(old(p).id()) >= proof::word::log(*old(p)).len() - 1, old(eyes).sees(old(q).id()) >= proof::word::log(*old(q)).len() - 1,
"""
STORED_TWICE = "fn stored_twice" + TWO_WORDS + """{
    write(x, 1, Release, Tracked(p), Tracked(eyes));
    write(y, 1, Relaxed, Tracked(q), Tracked(eyes));
}"""
FILE_CALL = ("stdio", "stream_lock.rs", "contend", "before, Some(call.tracked_take())", "before, None")
INITIAL_BORROW = ("wait", "gate_state.rs", "open_gate", "At::initial(content, word)", "At::initial(content, *(&word))")
SRAND_INPUT = ("velc-c", "stdlib.rs", "srand", "rng::srand(seed)", "rng::srand(seed ^ 1)")
L64A_TERMINATOR = ("intparse", "standalone.rs", "l64a", ".take(n + 1)", ".take(n)")
L64A_STORE = ("intparse", "standalone.rs", "l64a", "store_digit(slot, byte)", "store_digit(slot, 0)")
CPU_COUNT_BYTE = ("thread_meta", "standalone.rs", "count_step", "count_byte(byte)", "count_byte(byte ^ 1)")
A64L_SIXTH = ("intparse", "standalone.rs", "a64l", "a64_join(q[0], q[1], q[2], q[3], q[4], q[5])", "a64_join(q[0], q[1], q[2], q[3], q[4], 0)")
FRAME_BYPASS = ("confquery", "standalone.rs", "path_query", "Some(r) => r,",
                "Some(r) => { set_errno(22); r },")
ASSERT_ONLY = [SRAND_INPUT, L64A_TERMINATOR, L64A_STORE, CPU_COUNT_BYTE, A64L_SIXTH,
                ("civil", "standalone.rs", "timegm", "let r = sec;", "let r = sec.wrapping_add(1);"),
               ("intparse", "standalone.rs", "convert", "store_end(s, end, r.end,", "store_end(s, end, r.end ^ 1,"),
               ("intparse", "standalone.rs", "convert", "report(r.err, r.value,", "report(r.err ^ 1, r.value,"),
               ("intparse", "standalone.rs", "convert", "    assert(*frame == *old(frame));",
                "    set_framed(22, Tracked(frame));\n    assert(*frame == *old(frame));"),
               ("accounts", "utmp.rs", "__velc_utmpxname", "set_errno_with_receipt(95)", "set_errno_with_receipt(22)")]
# Wrong operands or results at the public representation entries, not in the trusted bit casts.
FLOAT_ENTRIES = [
    ("core", "velc-math/src/core.rs", name, right, wrong)
    for name, right, wrong in (
        ("fabs", "abs64(encode_binary64(x))", "encode_binary64(x)"),
        ("copysign", "encode_binary64(x), encode_binary64(y)", "encode_binary64(y), encode_binary64(x)"),
        ("__signbit", "sign64(encode_binary64(x))", "sign64(encode_binary64(x) ^ (1u64 << 63))"),
        ("finite", "finite64(encode_binary64(x))", "finite64(encode_binary64(x) & !(1u64 << 52))"),
        ("__fpclassify", "classify64(encode_binary64(x))", "classify64(encode_binary64(x) & !(1u64 << 52))"),
        ("fabsf", "abs32(encode_binary32(x))", "encode_binary32(x)"),
        ("copysignf", "encode_binary32(x), encode_binary32(y)", "encode_binary32(y), encode_binary32(x)"),
        ("__signbitf", "sign32(encode_binary32(x))", "sign32(encode_binary32(x) ^ (1u32 << 31))"),
        ("finitef", "finite32(encode_binary32(x))", "finite32(encode_binary32(x) & !(1u32 << 23))"),
        ("__fpclassifyf", "classify32(encode_binary32(x))", "classify32(encode_binary32(x) & !(1u32 << 23))"),
    )
]
X86_DECOMP = [
    ("core", "velc-math/src/decomp.rs", name, right, wrong)
    for name, right, wrong in (
        ("nextafter/1", "fp_effect64::<NAN_ADD>(x, y)", "fp_effect64::<NAN_ADD>(y, x)"),
        ("nextafterf/1", "fp_effect32::<NAN_ADD>(x, y)", "fp_effect32::<NAN_ADD>(y, x)"),
        ("frexp/1", "Tracked(slot.tracked_borrow_mut()), value);", "Tracked(slot.tracked_borrow_mut()), value ^ 1);"),
        ("frexpf/1", "Tracked(slot.tracked_borrow_mut()), value);", "Tracked(slot.tracked_borrow_mut()), value ^ 1);"),
        ("logb", "fp_effect64::<SQUARE>(x, 0.0)", "fp_effect64::<NAN_ADD>(x, 0.0)"),
        ("logbf", "fp_effect32::<SQUARE>(x, 0.0)", "fp_effect32::<NAN_ADD>(x, 0.0)"),
    )
]
# Returning zero instead of the native conversion loses the result for +1.
ARM_INTEGER = [("core", "velc-math/src/rounding_aarch64.rs", prefix + name, expr, "0")
               for name, expr in (("lrint", "fp::to_i64_64(fp::rint64(x))"), ("lrintf", "fp::to_i64_32(fp::rint32(x))"),
                                  ("lround", "fp::round_i64_64(x)"), ("lroundf", "fp::round_i64_32(x)"))
               for prefix in ("", "l")]
X86_INTEGER = [("core", "velc-math/src/rounding.rs", prefix + name, expr, "0")
               for name, expr in (("lrint", "mx_round64(x)"), ("lrintf", "mx_round32(x)")) for prefix in ("", "l")]
ARM_SELECTION = [("core", "velc-math/src/selection_aarch64.rs", f"f{op}{suffix}",
                  f"fp::{op}{width}(x, y)", "x")
                 for op in ("min", "max") for suffix, width in (("", 64), ("f", 32))]
X86_SELECTION = [("core", "velc-math/src/selection.rs", f"bits{width}",
                  f"encode_transport{width}::<true>(x)", f"encode_transport{width}::<true>(x) ^ 1")
                 for width in (32, 64)]
# Expose the NUL to the scan without lending the writable append window.
LCAT_WRITE_LOAN = ("core", STRING + "extended.rs", "shared_lcat_caller", "let cap = 2;", "let cap = 3;")
GMTIME_ADDRESS = ("civil", "standalone.rs", "__gmtime_r", "ptr_mut_write(out,", "ptr_mut_write(out.with_addr(out.addr() ^ 8),")
ARM_SUBSTRING_KEYS = ("core", STRING + "verified_find.rs", "both_marks", "both_key_mask(p,q,first,last,", "both_key_mask(p,q,last,last,")
# These calls meet the callee's preconditions. Only the result promise should fail.
POST_ONLY = [
    ("core", STRING + "wide.rs", "wcsnlen", "    let ghost view = if n == 0", "    if n == 0 { return 1; }\n    let ghost view = if n == 0"),
    ("core", STRING + "wide.rs", "wcsnlen", "unsafe { length(s, n, Tracked(words), Ghost(view)) }", "(unsafe { length(s, n, Tracked(words), Ghost(view)) }) ^ 1"),
    ("search", "standalone.rs", "insque", "insert_after(q, k, item), ring),", "insert_after(q, k+1, item), ring),"),
    ("search", "standalone.rs", "remque", "without(q, k), ring),", "without(q, k+1), ring),"),
    ("civil", "standalone.rs", "__month_to_secs", "musl_month_seconds(month as int, is_leap != 0)", "musl_month_seconds(month as int, is_leap != 0) + 86400int"),
    ("civil", "standalone.rs", "__year_to_secs", "musl_year_seconds(year as int)", "musl_year_seconds(year as int) + 86400int"),
    ("core", STRING + "width.rs", "wcwidth", "}\n    r\n}", "}\n    r ^ 1\n}"),
    ("core", "velc-sort/src/lib.rs", "bsearch",
     "unsafe {search_array(key as *const u8,base as *const Raw,n,size,cmp,cells,answers) as P}",
     "let hit = unsafe {search_array(key as *const u8,base as *const Raw,n,size,cmp,cells,answers) as P}; hit.with_addr(hit.addr() ^ 1)"),
    ("core", MEM + "extra.rs", "memrchr", "searching(&span, x, true)", "searching(&span, x ^ 1, true)"),
    ("core", MEM + "extra.rs", "memchr", "searching(&span, x, false)",
     "{ let r = searching(&span, x, false); r.with_addr(r.addr() ^ 1) }"),
    ("core", STRING + "lib.rs", "strcat", "\n    d\n}", "\n    s as *mut c_char\n}"),
    ("core", STRING + "lib.rs", "strncat", "\n    d\n}", "\n    s as *mut c_char\n}"),
    ("core", STRING + "extended.rs", "strlcpy", "Ghost(src)) }", "Ghost(src)) ^ 1 }"),
    ("core", STRING + "extended.rs", "strlcat", "\n    r.len\n}", "\n    r.len ^ 1\n}"),
    ("core", STRING + "length.rs", "quiet_marks", "let key = c;", "let key = c ^ 1;"),
    ("core", STRING + "lib.rs", "strchr", "find(s, c, false,", "find(s, c, true,"),
    ("core", STRING + "lib.rs", "strchrnul", "find(s, c, true,", "find(s, c, false,"),
    ("core", STRING + "compatibility.rs", "index", "strchr(s, c,", "strchr(s, c ^ 1,"),
    ("core", STRING + "compatibility.rs", "rindex", "strrchr(s, c,", "strrchr(s, c ^ 1,"),
    ("core", STRING + "lib.rs", "strncpy", "n, true, false,", "n, false, false,"),
    ("core", STRING + "lib.rs", "stpncpy", "n, true, true,", "n, true, false,"),
    ("core", STRING + "verified_copy.rs", "put", "put_at(at, b,", "put_at(at, b ^ 1,"),
    ("core", STRING + "verified_copy.rs", "put_zeros", "pad_at(start, end-from,", "pad_at(start, (end-from).min(1),"),
    ("core", "velc-path/src/lib.rs", "literal", "if slash { &[b'/', 0] } else { &[b'.', 0] }",
     "if slash { &[b'.', 0] } else { &[b'/', 0] }"),
    ("intparse", "standalone.rs", "store_end", "with_addr(s.addr().wrapping_add(offset))",
     "with_addr(s.addr().wrapping_add(offset.wrapping_add(1)))"),
    *(("intparse", "standalone.rs", name, f"convert::<{signed}>", f"convert::<{wrong}>")
      for signed, wrong, names in (("true", "false", "strtol strtoll strtoimax"), ("false", "true", "strtoul strtoull strtoumax"))
      for name in names.split()),
    ("confquery", "standalone.rs", "path_query", "set_framed(22, Tracked(frame))", "set_framed(95, Tracked(frame))"),
    ("confquery", "standalone.rs", "path_query", "Some(r) => r,", "Some(r) => { set_framed(22, Tracked(frame)); r },"),
    *(("confquery", "standalone.rs", name, "path_query(k, Tracked(frame))", "path_query(k, Tracked(frame)) ^ 1")
      for name in ("fpathconf", "pathconf")),
    ("velc-c", "stdlib.rs", "rand_r", "rng::rand_r(seed)", "rng::rand_r(seed) ^ 1"),
    ("velc-os", "rng.rs", "rand_r", "*seed = next;", "*seed = next ^ 1;"),
    ("velc-misc", "subopt.rs", "getsubopt", "return i as i32;", "return (i as i32) ^ 1;"),
    ("velc-misc", "subopt.rs", "getsubopt", "p.with_addr(p.addr() + v)", "p.with_addr(p.addr() + v.saturating_sub(v))"),
    ("core", STRING + "wide.rs", "wcscmp", "compare(s,t,usize::MAX,step", "compare(s,t,0,step.min(1)"),
    ("core", STRING + "wide.rs", "wcsncmp", "compare(s,t,n,1", "compare(s,t,n.saturating_sub(n),1"),
    *(("core", STRING + "wide.rs", name, "collate(s,t,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))",
       "collate(s,t,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b)) ^ 1") for name in ("wcscoll", "wcscoll_l")),
    ("core", STRING + "lib.rs", "strcmp", "usize::MAX, false, Tracked(ma)", "usize::MAX, true, Tracked(ma)"),
    ("core", STRING + "lib.rs", "strncmp", "n, false, Tracked(ma)", "0, false, Tracked(ma)"),
    ("core", STRING + "lib.rs", "strspn", "accept as *const u8, true,", "accept as *const u8, false,"),
    *(("core", STRING + "compatibility.rs", name, "strcmp(a, b, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv))",
       "strcmp(b, a, Tracked(mb), Ghost(bv), Tracked(ma), Ghost(av))") for name in ("strcoll", "strcoll_l")),
    ("core", STRING + "compatibility.rs", "strverscmp",
     "compare_versions(a as *const u8, b as *const u8, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv))",
     "compare_versions(b as *const u8, a as *const u8, Tracked(mb), Ghost(bv), Tracked(ma), Ghost(av))"),
    ("velc-thread", "attributes.rs", "update_word", "*w=encode_word(*w,k,n);", "*w=encode_word(*w,k,n) ^ 1;"),
    *(("velc-c", "pthread.rs", f"pthread_{name}", f"update_word(a, WordAttr::{field}, n, 0)",
       f"update_word(a, WordAttr::{field}, n ^ 1, 0)") for name, field in (
        ("mutexattr_settype", "Kind"), ("mutexattr_setpshared", "Shared"), ("condattr_setclock", "Clock"),
        ("condattr_setpshared", "CondShared"), ("barrierattr_setpshared", "BarrierShared"),
    )),
    ("termios", "standalone.rs", "grantpt", "\n    0\n", "\n    -1\n"),
    ("termios", "standalone.rs", "cfgetispeed", "Tracked(c)), true)", "Tracked(c)), false)"),
    ("termios", "standalone.rs", "cfgetospeed", "Tracked(c)), false)", "Tracked(c)), true)"),
    ("termios", "standalone.rs", "cfmakeraw", "Tracked(cc), [0, 1]", "Tracked(cc), [1, 0]"),
    ("termios", "standalone.rs", "cfmakeraw", "Tracked(flags), [i, o, c, l]", "Tracked(flags), [o, i, c, l]"),
    *(("velc-math", "complex.rs", name, f"im: decode_binary{width}(flip{width}(encode_binary{width}(a.im)))", "im: a.im")
      for name, width in (("conj", 64), ("conjf", 32))),
    *(("velc-c", "complex.rs", name, f"complex::{name}(a)", "a") for name in ("conj", "conjf")),
    *(("netdb", "reference_empty.rs", name, "core::ptr::null_mut()", "core::ptr::null_mut::<u8>().with_addr(1)")
      for name in "gethostent getnetent getnetbyaddr getnetbyname getservent".split()),
    *(("stdio", "stdio_ext.rs", name, right, wrong) for name, right, wrong in (
        ("__freading", "\n        true\n", "\n        false\n"), ("__fwriting", "\n        true\n", "\n        false\n"),
        ("__freadahead", ".unread()", ".pending()"), ("__fpending", ".pending()", ".unread()"),
        ("__fbufsize", ".capacity()", ".pending()"), ("__flbf", ">= 0i32", "> 0i32"),
        ("__freadable", "& NO_READ == 0u32", "& NO_READ != 0u32"),
        ("__fwritable", "& NO_WRITE == 0u32", "& NO_WRITE != 0u32"),
        ("__fsetlocking", "\n    0\n", "\n    1\n"),
    )),
    *(("accounts", "reference_empty.rs", name, "\n    0\n", "\n    1\n") for name in ("gethostid", "lckpwdf", "ulckpwdf")),
    ("accounts", "reference_empty.rs", "getspent", "ptr::null_mut()", "ptr::null_mut::<Spwd>().with_addr(1)"),
    ("net_unit", "legacy.rs", "inet_makeaddr", "class_join(n, h)", "class_join(h, n)"),
    ("net_unit", "legacy.rs", "inet_lnaof", "class_pair(h).1", "class_pair(h).0"),
    ("net_unit", "legacy.rs", "inet_netof", "class_pair(h).0", "class_pair(h).1"),
    *(("net_unit", "ether.rs", name, "\n    -1\n", "\n    0\n") for name in ("ether_line", "ether_hostton", "ether_ntohost")),
    ("accounts", "utmp.rs", "__velc_utmpxname", "\n    -1\n", "\n    0\n"),
    *(("spawn", "standalone.rs", f"posix_spawnattr_{op}sched{field}", "{ SCHED_ATTR_ENOSYS }", "{ 0 }")
      for op in ("get", "set") for field in ("param", "policy")),
    *(("spawn", "standalone.rs", f"posix_spawnattr_{name}", right, wrong) for name, right, wrong in (
        ("init", "ptr_mut_write(a, Tracked(p), Attr {\n        flags: 0", "ptr_mut_write(a, Tracked(p), Attr {\n        flags: 1"),
        ("destroy", "{ 0 }", "{ 1 }"),
        ("setflags", "return 22;", "return 0;"),
        ("getflags", "a.flags as i16);", "(a.flags as i16) ^ 1);"),
        ("setpgroup", "a.pgroup = g;", "a.flags = g;"),
        ("getpgroup", "a.pgroup);", "a.pgroup ^ 1);"),
        ("setsigdefault", "a.defaults = *input;", "a.mask = *input;"),
        ("setsigmask", "a.mask = *input;", "a.defaults = *input;"),
        ("getsigdefault", "ptr_mut_write(out, Tracked(p), a.defaults);", "ptr_mut_write(out, Tracked(p), a.mask);"),
        ("getsigmask", "ptr_mut_write(out, Tracked(p), a.mask);", "ptr_mut_write(out, Tracked(p), a.defaults);"),
    )),
    ("velc-c", "pthread.rs", "pthread_attr_setscope", "scope_result(n)", "scope_result(n ^ 1)"),
    ("velc-c", "pthread.rs", "pthread_attr_getscope", "ptr_mut_write(out, Tracked(p), value)", "ptr_mut_write(out, Tracked(p), value ^ 1)"),
    *(("velc-c", "pthread.rs", f"pthread_{kind}attr_get{field}",
       "ptr_mut_write(out, Tracked(p), value)", "ptr_mut_write(out, Tracked(p), value ^ 1)")
      for kind, fields in (("mutex", "type robust protocol pshared"), ("cond", "clock pshared"), ("barrier", "pshared"))
      for field in fields.split()),
    *(("velc-c", "pthread.rs", f"pthread_attr_get{field}",
       "ptr_mut_write(out, Tracked(p), value)", "ptr_mut_write(out, Tracked(p), value ^ 1)")
      for field in "detachstate inheritsched schedpolicy schedparam guardsize".split()),
    ("velc-c", "pthread.rs", "pthread_attr_getstacksize", "ptr_mut_write(size, Tracked(p), value)",
     "ptr_mut_write(size, Tracked(p), value ^ 1)"),
    *(("velc-c", "pthread.rs", f"pthread_{kind}_destroy", "{0}", "{1}")
      for kind in "attr mutexattr condattr barrierattr".split()),
    *(("velc-c", "pthread.rs", f"pthread_{kind}_destroy", "\n    0\n", "\n    1\n")
      for kind in ("rwlockattr", "rwlock")),
    ("thread_unit", "standalone.rs", "__velc_equal", "(a.addr() == b.addr()) as i32", "(a.addr() == a.addr()) as i32"),
    *(("intparse", "standalone.rs", name, f"\n    word as {ty}\n", f"\n    (word ^ 1) as {ty}\n")
      for name, ty in (("atoi", "c_int"), ("atol", "c_long"), ("atoll", "c_longlong"))),
    *(("velc-math", "complex.rs", f"c{part}{suffix}", f"    a.{field}\n", f"    a.{wrong}\n")
      for part, field, wrong in (("real", "re", "im"), ("imag", "im", "re")) for suffix in ("", "f")),
    *(("accounts", "utmp.rs", name, "ptr::null_mut()", "ptr::null_mut::<u8>().with_addr(1)")
      for name in ("getutxent", "getutxid", "getutxline", "pututxline")),
    ("core", "velc-string/src/verified_scan.rs", "stop_marks",
     "stop_mask(p, q, Ghost(a), Ghost(b), Ghost(i),\n        Tracked(ma.read(a, av)), Ghost(av), Tracked(mb.read(b, bv)), Ghost(bv))",
     "stop_mask(p, p, Ghost(a), Ghost(a), Ghost(i),\n        Tracked(ma.read(a, av)), Ghost(av), Tracked(ma.read(a, av)), Ghost(av))"),
    ("core", EXTENT, "element", "ptr_add(p, i)", "ptr_add(p, 0)"),
    ("core", "velc-string/src/length.rs", "observe",
     "ptr_add(s as *mut u8, i) };\n    let ghost origin = scan_origin(*mv, s, view);\n    proof { assert(scan_lanes(*mv, s, view, origin)); }\n"
     "    let tracked cell = mv.tracked_borrow(origin + i);\n    proof { assert(*cell == mv[origin+i]); }",
     "ptr_add(s as *mut u8, 0) };\n    let ghost origin = scan_origin(*mv, s, view);\n    proof { assert(scan_lanes(*mv, s, view, origin)); }\n"
     "    let tracked cell = mv.tracked_borrow(origin + 0);\n    proof { assert(*cell == mv[origin+0]); }"),
    ("velc-base", "raw.rs", "errno_pointer", "tc.addr() + checks::ERRNO_OFFSET",
     "tc.addr() + (checks::ERRNO_OFFSET - 4)"),
    *(("core", "velc-ctype/src/lib.rs", f"__{name}_l", f"{name}(c)", f"{name}(0)")
      for name in "isalnum isalpha isblank iscntrl isdigit isgraph islower isprint ispunct isspace isupper isxdigit tolower toupper".split()),
    ("intparse", "standalone.rs", "a64l", "\n    w as i32 as i64\n", "\n    w as i64\n"),
    ("velc-bytes", "wmem.rs", "wmemchr", "source.addr() + i * 4", "source.addr() + i * 0"),
    ("velc-bytes", "wmem.rs", "wmemcmp", "cmp(a, b, n, Tracked(words))", "cmp(b, a, n, Tracked(words))"),
    ("net_unit", "wire.rs", "ns_get16", "load16(p, Tracked(input))", "load16(p, Tracked(input)) ^ 1"),
    ("net_unit", "wire.rs", "ns_get32", "load32(p, Tracked(input))", "load32(p, Tracked(input)) ^ 0x80000000"),
    ("net_unit", "wire.rs", "ns_put16", "Tracked(out), [a, b]", "Tracked(out), [b, a]"),
    ("net_unit", "wire.rs", "ns_put32", "Tracked(out), [a, b, c, d]", "Tracked(out), [a, b, d, c]"),
    *(("net_unit", "ip.rs", name, f"checks::swap{width}(x)", f"checks::swap{width}(x ^ 1)")
      for width, names in ((16, ("htons", "ntohs")), (32, ("htonl", "ntohl"))) for name in names),
    *FLOAT_ENTRIES,
    ("wctype", "standalone.rs", "lookup", "proof { packed_certificate(); }",
     "if c == u32::MAX { return Some((0, 0, 0, 0, 0)); } proof { packed_certificate(); }"),
    ("wctype", "descriptor.rs", "value", "\n        row.1\n", "\n        row.1 ^ 1\n"),
    ("wctype", "standalone.rs", "wctype", "\n    r\n", "\n    r ^ 1\n"),
    ("wctype", "standalone.rs", "wctrans", "ptr::null::<i32>().with_addr(r)", "ptr::null::<i32>().with_addr(r ^ 1)"),
    ("wctype", "standalone.rs", "__wctype_l", "wctype(s, Tracked(bytes))", "wctype(s, Tracked(bytes)) ^ 1"),
    ("wctype", "standalone.rs", "__wctrans_l", "wctrans(s, Tracked(bytes))", "wctrans(s, Tracked(bytes)).with_addr(0)"),
    ("wctype", "standalone.rs", "iswctype", "bit(tag)", "bit(tag ^ 1)"),
    ("wctype", "standalone.rs", "__iswctype_l", "iswctype(c, t)", "iswctype(c, t) ^ 1"),
    *(("wctype", "standalone.rs", name, f"{{ shifted(c, r.{field}) }})",
       f"{{ shifted(c, r.{field}) }}) ^ 1") for name, field in (("towlower", 3), ("towupper", 4))),
    ("wctype", "standalone.rs", "towctrans", "1 => towupper(c),", "1 => towupper(c) ^ 1,"),
    ("wctype", "standalone.rs", "__towlower_l", "towlower(c)", "towlower(c) ^ 1"),
    ("wctype", "standalone.rs", "__towupper_l", "towupper(c)", "towupper(c) ^ 1"),
    ("wctype", "standalone.rs", "__towctrans_l", "towctrans(c, t)", "towctrans(c, t) ^ 1"),
    ("wctype", "standalone.rs", "iswspace", "| 0x85 |", "| 0x84 |"),
    *(("wctype", "standalone.rs", f"isw{kind}", f"iswctype(c, {tag})", f"iswctype(c, {tag}) ^ 1")
      for tag, kind in enumerate("alnum alpha blank cntrl digit graph lower print punct space upper xdigit".split(), 1)
      if kind != "space"),
    *(("wctype", "standalone.rs", f"__isw{kind}_l", f"isw{kind}(c)", f"isw{kind}(c) ^ 1")
      for kind in "alnum alpha blank cntrl digit graph lower print punct space upper xdigit".split()),
    ("velc-os", "rng.rs", "srand", "store_seed(&STATE, initial(seed))", "store_seed(&STATE, 0)"),
    ("cpuclock", "standalone.rs", "difftime", "seconds_difference(t, base)", "seconds_difference(base, t)"),
    ("intparse", "standalone.rs", "l64a", "l64a_buffer_address()", "core::ptr::null_mut()"),
    ("velc-math", "complex.rs", "cproj", "project64(encode_binary64(a.re), encode_binary64(a.im))", "project64(encode_binary64(a.im), encode_binary64(a.re))"),
    ("velc-math", "complex.rs", "cprojf", "project32(encode_binary32(a.re), encode_binary32(a.im))", "project32(encode_binary32(a.im), encode_binary32(a.re))"),
    *(("velc-c", "complex.rs", name, f"complex::{name}(a)", "a")
      for name in ("cproj", "cprojf")),
    ("core", "velc-math/src/decomp.rs", "modf", "decode_binary64(whole));", "decode_binary64(frac));"),
    ("core", "velc-math/src/decomp.rs", "modff", "decode_binary32(whole));", "decode_binary32(frac));"),
    ("confquery", "standalone.rs", "confstr", "\n    total\n", "\n    copied\n"),
    ("core", STRING + "wide.rs", "collate", "ordered(p,q,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))",
     "ordered(p,q,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b)) ^ 1"),
]
X86_RECORD_HEAD = ("rt", "startup_checks.rs", "new_record", "head:tp+ROBUST_HEAD", "head:tp+(ROBUST_HEAD+8)")
ARM_RECORD_HEAD = ("rt", "tls_above.rs", "place", "head: record + ROBUST_HEAD", "head: record + (ROBUST_HEAD + 8)")
# The generated comparison checks a promise against its definition. Each edit
# names the symbol and the obligation the comparison must fail to establish.
ENTRY_OBLIGATIONS = {
    ("velc-alloc", ENTRY, None, "at@.addr % 16 == 0", "at@.addr % 32 == 0"): ("malloc", "postcondition"),
    ("velc-alloc", ENTRY, None, "requires { at@.addr != 0 ==> own is Some && owns(own, at, own->0.size()) }",
     "requires { at@.addr != 0 ==> own is Some }"): ("free", "precondition"),
    ("velc-c", ENTRY, None, "requires { terminated(path) }", "requires { true }"): ("__velc_open_plain", "precondition"),
}
ROWS = [
    *ASSERT_ONLY,
    ("core", "velc-sort/src/lib.rs", "qsort", "let ctx=cmp as P;", "let ctx=null_mut::<c_void>();"),
    FRAME_BYPASS,
    LCAT_WRITE_LOAN,
    GMTIME_ADDRESS,
    ("civil", "standalone.rs", "__velc_tm_seconds", "field::<5>(tm, Tracked(c))", "field::<4>(tm, Tracked(c))"),
    ("civil", "standalone.rs", "__gmtime_r", "\n    out\n}", "\n    out.with_addr(out.addr() ^ 8)\n}"),
    ("civil", "standalone.rs", "__gmtime_r", "set_framed(75,", "set_framed(22,"),
    ("civil", "standalone.rs", "timegm", "set_framed(75,", "set_framed(22,"),
    ("velc-boot", "lib.rs", "relocate_value", "base.wrapping_add(entry)", "base.wrapping_add(0)"),
    *ENTRY_OBLIGATIONS,
    ("velc-alloc", "block.rs", "give", "room.split(start, size)", "room.split(start, size + 1)"),
    ("velc-c", "errno.rs", None, "    ensures errno_field(at),\n    opens_invariants none\n    no_unwind\n{\n    errno_pointer()", "    ensures true,\n    opens_invariants none\n    no_unwind\n{\n    errno_pointer()"),
    # A path of which nobody knows that it ends.
    ("velc-base", "plain.rs", None, "", "fn anywhere(path: *const c_char) -> c_int { unsafe { open_path(path, 0, 0) } }"),
    # Another call than the one that reads the path, a descriptor for an error.
    ("velc-base", "plain.rs", "open_path", "open_args(None, path as usize, flags", "open_args(Some(0), path as usize, flags"),
    ("velc-base", "raw.rs", "wrap", "    value\n", "    0\n"),
    ("netdb", "local.rs", None, "", """fn anywhere(path: *const core::ffi::c_char) -> i32 {
    unsafe { __velc_open_plain(path, 0, 0) }
}"""),
    # A caller uses a block that it did not get, for more bytes, or after it is gone.
    ("velc-base", "heap.rs", "boxed", "if block.addr() == 0 {", "if false {"),
    ("velc-base", "heap.rs", "boxed", "request::<T>(size_of::<T>())", "request::<T>(1)"),
    # Break the handoff itself, then let the end of the block wrap by one.
    ("velc-base", "heap.rs", "checked_release", "Tracked(Some(entry::Own { bytes, right }))", "Tracked(None)"),
    ("velc-base", "heap.rs", "checked_release", "data@.addr + size <= usize::MAX", "data@.addr + size <= usize::MAX + 1"),
    ("velc-base", "heap.rs", None, "", """fn twice(p: *mut u64, Tracked(one): Tracked<One<u64>>)
    requires one.at(p), p@.addr != 0,
{
    let tracked (bytes, right) = unboxed(p, one);
    unsafe { checked_release(p, Ghost(width::<u64>()), Tracked(bytes), Tracked(right)) };
    let tracked (bytes, right) = unboxed(p, one);
    unsafe { checked_release(p, Ghost(width::<u64>()), Tracked(bytes), Tracked(right)) };
}"""),
    ("velc-base", "heap/entry.rs", None, "", """fn stranger(p: *mut u8, Tracked(own): Tracked<Own>)
{
    unsafe { free(p, Tracked(Some(own))) }
}"""),
    ("velc-base", "errno.rs", None, "", "fn elsewhere(at: *mut i32, Tracked(mine): Tracked<&Mine>) { let _written = store(at, 1, Tracked(mine)); }"),
    # The place is that of an errno, but of another thread, and the right to it goes there.
    ("velc-base", "errno.rs", None, "", """fn of_another(at: *mut i32)
    requires crate::words::errno_field(at),
{
    let (_, Tracked(mine)) = place();
    let _written = store(at, 1, Tracked(&mine));
}"""),
    ("velc-base", "errno.rs", None, "", "proof fn sent() { must_send::<Mine>(); }\nproof fn must_send<T: Send>() {}"),
    # The state behind a lock is left in a wrong condition, or used without the lock.
    ("random", "standalone.rs", "setstate", "Raw(p as *mut u8), n, i, j }", "Raw(p as *mut u8), n, i: 63, j }"),
    ("random", "standalone.rs", "ring", "payload_at(n - 1) + 4", "payload_at(n - 1) + 8"),
    ("random", "standalone.rs", None, "", "fn careless(held: velc_lock::locked::Held<'_, State>) { held.leave() }"),
    ("random", "standalone.rs", None, "", """fn late(held: velc_lock::locked::Held<'_, State>)
    requires held.state().good(),
{
    let mut held = held;
    held.leave();
    let _ = held.state_mut();
}"""),
    # The right of the only thread is used twice.
    ("velc-base", "alone.rs", None, "", """fn twice(alone: Alone, to: &Settled<u32>) {
    let mut one = alone;
    let mut two = alone;
    to.set(&mut one, 1);
    to.set(&mut two, 2);
}"""),
    ("velc-lock", LOCK, "queue", "a, AWAITED, Ordering", "a, HELD, Ordering"),
    ("velc-lock", LOCK, "queue", "if old == FREE {\n            return", "if old != AWAITED {\n            return"),
    ("velc-lock", LOCK, "give_back", "if old == AWAITED {", "if old == HELD {"),
    ("velc-lock", LOCK, "attempt", "a, FREE, HELD,", "a, HELD, HELD,"),
    ("velc-lock", LOCK, "give_back", "a, FREE, Ordering", "a, HELD, Ordering"),
    # The right to storage is usable only at the release write the owner acquired.
    ("velc-lock", LOCK, "attempt", "HELD, Ordering::Acquire", "HELD, Ordering::Relaxed"),
    ("velc-lock", LOCK, "queue", "AWAITED, Ordering::Acquire", "AWAITED, Ordering::Relaxed"),
    ("velc-lock", LOCK, "give_back", "FREE, Ordering::Release", "FREE, Ordering::Relaxed"),
    ("velc-lock", LOCK, "give_back", "c.available = Some(transfer.sent_right());", ""),
    ("velc-lock", "view.rs", None, "", """proof fn old_write<R>(tracked t: Transfer<R>, tracked right: At<R>)
    requires t.read() == Some(Write { index: right.write().index + 1, ..right.write() }),
{ t.open(right); }"""),
    ("velc-lock", "view.rs", None, "", "proof fn shared_receipt() { crate::seen::everywhere::<Transfer<()>>(); }"),
    ("velc-alloc", "guarded.rs", "leave",
     "        key.put_storage::<Stored>(Ghost(&self.locked), Tracked(self.pocket.borrow()), Tracked(ticket));\n", ""),
    ("textdomain", "standalone.rs", "textdomain", "    put_back(gate, &mut guard, ticket);\n", ""),
    ("textdomain", "standalone.rs", "textdomain", """        put_back(gate, &mut guard, Tracked(ticket));
        assert(guard.guard_key().slot_ready());
        return __gettextdomain();""", """        assert(guard.guard_key().slot_ready());
        return __gettextdomain();"""),
    ("textdomain", "standalone.rs", "textdomain", """        long_name();
        put_back(gate, &mut guard, Tracked(ticket));""", "        long_name();"),
    ("textdomain", "standalone.rs", "textdomain", """    if dest.addr() == 0 {
        put_back(gate, &mut guard, Tracked(ticket));""", "    if dest.addr() == 0 {"),
    ("textdomain", "standalone.rs", "textdomain", "install(src, dest, n, fresh,", "install(src, dest, n - 1, fresh,"),
    ("textdomain", "standalone.rs", "textdomain", "install(src, dest, n, fresh,", "install(dest as *const c_char, dest, n, fresh,"),
    ("textdomain", "standalone.rs", None, "", """fn safe_loan(guard: &mut Guard<'_>) {
    let _key = guard.borrow_guard_key();
}"""),
    ("textdomain", "standalone.rs", "choose_domain", "{match published {Some(p)=>p,None=>fallback}}",
     "{match published {Some(_p)=>fallback,None=>fallback}}"),
    ("velc-lock", "pocket.rs", None, "", """proof fn take_twice<R>(tracked p: &Pocket<R>, tracked permit: &mut GhostVar<bool>,
    tracked first: OpenInvariantCredit, tracked second: OpenInvariantCredit)
    requires old(permit).id() == p.pocket_name(), old(permit)@,
    opens_invariants [p.namespace()],
{
    let tracked _one = p.take(permit, first);
    let tracked _two = p.take(permit, second);
}"""),
    # A thread forgets that it has to wake another one, or that it was woken.
    ("velc-lock", LOCK, "give_back", "unpark(a, 129, Tracked(inv), Tracked(share))", "Tracked(no_share(inv.constant().lock.book))"),
    ("velc-lock", LOCK, "queue", "        proof { mine = after; }", "        proof { mine = no_share(inv.constant().lock.book); }"),
    # A wakeup and a sleep that do not meet, and a sleep whatever the value is.
    ("velc-lock", LOCK, "give_back", "unpark(a, 129,", "unpark(a, 1,"),
    ("velc-lock", LOCK, "queue", "park(a, 128,", "park(a, 0,"),
    ("velc-lock", LOCK, "queue", "128, AWAITED,", "128, HELD,"),
    # A signal took the thread out of the line of the kernel, and its call goes on:
    # nobody counts that.
    ("velc-lock", "futex.rs", "park/2", "else { on_return(&mut $c, m, inv.constant(), before, End::Left) });", "else { m });"),
    ("velc-thread", "velc-lock/src/futex.rs", "wait_in_crowd", "else { on_crowd_return(&mut c, inv.constant(), before, End::Left) }", "else {}"),
    # The list of a private condition: a receipt said to have read an older write, the list put at one,
    # and used after the release that should have passed it on.
    ("wait", "gate_state.rs", "on_enter", "    (share, s.content.tracked_take().open_acquired(eyes))",
     """    assert(eyes.receipt().read == Some(super::proof::view::Write { word: k.lock.word, index: last(before.lock.word).index - 1 }));
    (share, s.content.tracked_take().open_acquired(eyes))"""),
    ("wait", "gate_state.rs", "on_exit", "content.publish(eyes, s.lock.word)", "content.publish(eyes, before.lock.word)"),
    INITIAL_BORROW,
    ("wait", "gate.rs", "unlock", """    let tracked content = Staged::stage(content, &*eyes);
    let order = Release;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = seen::swap(gate, 0, order, Tracked(&mut c.lock.word), Tracked(eyes));
        proof { share""", """    let order = Release;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = seen::swap(gate, 0, order, Tracked(&mut c.lock.word), Tracked(eyes));
        proof { let tracked content = Staged::stage(content, &*eyes); share"""),
    ("wait", "gate_state.rs", "on_return", "shared::on_return(&mut s.lock, share, k.lock, before.lock, end)",
     "if end is Left { share } else { shared::on_return(&mut s.lock, share, k.lock, before.lock, end) }"),
    ("wait", "normal.rs", "park", "else { on_return(&mut c, m, inv.constant(), before, End::Left) });", "else { m });"),
    ("sem", "standalone.rs", "wait_once", "if leaves(before.queue@, c.queue@) {", "if false {"),
    # No thread sleeps any more, says a thread that gets the lock.
    ("velc-lock", "shared.rs", "on_take", "taken: a.taken + 1, ..a };", "taken: a.taken + 1, asleep: 0, ..a };"),
    # The caller hears that it owns the lock, although it does not.
    ("velc-lock", LOCK, "try_acquire", "if got {", "if !got {"),
    ("velc-lock", LOCK, "acquire", "if got { Tracked((rest, right.tracked_unwrap())) }", "if !got { Tracked((rest, right.tracked_unwrap())) }"),
    ("velc-lock", LOCK, "release", "let Tracked(_share) = give_back(&self.0, Tracked(inv), Tracked((share, storage)));",
     "let Tracked(_share): Tracked<Share> = Tracked(share);"),
    # A thread releases the lock twice, or another one than it got.
    ("velc-lock", LOCK, None, "", """fn twice(lock: &Lock) {
    let key = lock.acquire();
    lock.release(key);
    lock.release(key);
}"""),
    ("velc-lock", LOCK, None, "", """fn other(a: &Lock, b: &Lock) {
    let key = a.acquire();
    b.release(key);
}"""),
    # A copy to bytes that nobody gave.
    ("ldso", "stores.rs", "apply", "source(self.address, n, Ghost(at), Tracked(&*row))", "source(self.address, n, Ghost(core::ptr::null_mut()), Tracked(&*row))"),
    # A range of pages that have another size than those of the kernel.
    ("ldso", "mapping.rs", "place", "offset, Ghost(page as int))", "offset, Ghost(2 * page as int))"),
    # Another meaning of the word than the one that its type has.
    ("velc-lock", LOCK, None, "", """fn odd(a: &core::sync::atomic::AtomicU32) -> (r: Tracked<&Marked>)
    ensures of_unsigned(a, r@, plain(), 128),
{
    live_marked(a)
}"""),
    ("stdio", "stream_lock.rs", None, "", """fn twice(a: &Lock, Tracked(inv): Tracked<&Marked>, Tracked(held): Tracked<Held>)
    requires of_unsigned(&a.owner, inv, marked(), 128), has(held.0, inv, owner()), holds_slot(held.1, inv),
{
    a.free(Tracked(inv), Tracked(held));
    a.free(Tracked(inv), Tracked(held));
}"""),
    ("stdio", "stream_lock.rs", "attempt", "0, id, Ordering::Acquire", "0, id, Ordering::Relaxed"),
    ("stdio", "stream_lock.rs", "contend", "0, pending, Ordering::Acquire", "0, pending, Ordering::Relaxed"),
    ("stdio", "stream_lock.rs", "give_back", "0, Ordering::Release", "0, Ordering::Relaxed"),
    ("stdio", "stream_lock.rs", "give_back", "c.available = Some(transfer.sent_right());", ""),
    ("stdio", "stream_lock.rs", "contend", "a, 0, pending,", "a, 0, id,"),
    ("stdio", "stream_lock.rs", "contend", "a, previous, wait,", "a, previous, id,"),
    FILE_CALL,
    ("stdio", "stream_lock.rs", "give_back", "if wake_needed(old)", "if !wake_needed(old)"),
    ("stdio", "stream_lock.rs", "give_back", "unpark(a, 129, Tracked(inv), Tracked(share))", NOTHING_OWED),
    ("stdio", "stream_lock.rs", "contend", "park(a, 128,", "park(a, 0,"),
    ("stdio", "stream_lock.rs", "abandon", "a, ENDED,", "a, 0,"),
    ("stdio", "reads.rs", "next_with", "Some(c) => ((c as i32, false), true),", "Some(c) => ((c as i32 ^ 1, false), true),"),
    ("stdio", "reads.rs", "next_with", "call.step = Some(ByteStep", "call.errno = None; call.step = Some(ByteStep"),
    ("stdio", "reads.rs", "put_with", "after: self@, fast_path: true, external: false", "after: before, fast_path: true, external: false"),
    ("stdio", "reads.rs", "put_with", "proof { call.step = Some(ByteStep", "proof { call.errno = None; call.step = Some(ByteStep"),
    ("stdio", "streams.rs", "getc_unlocked", "unsafe { get_byte_with(stream, Tracked(call)) }", "(unsafe { get_byte_with(stream, Tracked(call)) }) + 1"),
    ("stdio", "streams.rs", "fgetc_shared", "let r = unsafe { get_held(f, Ghost(&guard), Tracked(call)) };\n    guard.finish();\n    r", "guard.finish();\n    unsafe { get_held(f, Ghost(&guard), Tracked(call)) }"),
    ("stdio", "streams.rs", "fputc", "let r = unsafe { put_held(c, f, Ghost(&guard), Tracked(call)) };\n        guard.finish();\n        r", "guard.finish();\n        unsafe { put_held(c, f, Ghost(&guard), Tracked(call)) }"),
    ("stdio", "streams.rs", "fputc", "if solo {", "if !solo {"),
    ("stdio", "streams.rs", "fgetc", "if solo {", "if !solo {"),
    ("stdio", "streams.rs", "putc", "unsafe { fputc(c, stream, Tracked(call)) }", "unsafe { fputc(c ^ 1, stream, Tracked(call)) }"),
    ("stdio", "streams.rs", "getc", "unsafe { fgetc(stream, Tracked(call)) }", "(unsafe { fgetc(stream, Tracked(call)) }) + 1"),
    ("stdio", "stream_lock.rs", "elision", "if threaded {", "if !threaded {"),
    ("stdio", "stream_lock.rs", "elision", "if shared {", "if !shared {"),
    ("stdio", "stream_lock.rs", "tid_for", "if cached != 0 && cached <= ID_MASK {", "if cached <= ID_MASK {"),
    ("stdio", "stream_lock.rs", "tid_for", "if cached != 0 && cached <= ID_MASK {", "if cached != 0 {"),
    ("stdio", "stream_lock.rs", "tid_for", "        cached\n", "        if cached == 1 { 2 } else { cached }\n"),
    ("stdio", "stream_lock.rs", "own", "Fresh { inv, share, slot, tid: id }", "Fresh { inv, share, slot, tid: 0 }"),
    ("stdio", "stream_lock.rs", "acquire", "self.own(id, previous);", "self.own(previous, id);"),
    ("stdio", "stream_lock.rs", "acquire", "(true, Tracked(Some(key)))", "(true, Tracked(None))"),
    ("stdio", "stream_lock.rs", "lower_depth", "(left == 0, Ghost(depth))", "(left == 1, Ghost(depth))"),
    ("stdio", "stream_lock.rs", "leave", "if last {", "if !last {"),
    ("stdio", "stream_lock.rs", "hold_for", "active: Ghost(true), thread_bound: PhantomData", "active: Ghost(false), thread_bound: PhantomData"),
    ("stdio", "stream_lock.rs", "finish", "self.acquired = false;", "self.acquired = true;"),
    ("stdio", "stream_lock.rs", "own", "if got { Tracked((rest, slot.tracked_unwrap())) }", "if !got { Tracked((rest, slot.tracked_unwrap())) }"),
    ("stdio", "stream_lock.rs", "try_own", "told(got,", "told(!got,"),
    ("stdio", "stream_lock.rs", "contended", "contend(&self.owner, id, Tracked(inv), Tracked(share), Tracked(call))", """{
        let Tracked(held) = contend(&self.owner, id, Tracked(inv), Tracked(share), Tracked(call));
        let tracked (_, slot) = held;
        Tracked((no_share(inv.constant().lock.book), slot))
    }"""),
    ("thread_sync_extra", "standalone.rs", "enter", "gate_handoff(resumed)", "gate_handoff(false)"),
    ("thread_sync_extra", "standalone.rs", "give_back", "if gate_waiting(old)", "if !gate_waiting(old)"),
    ("thread_sync_extra", "standalone.rs", "give_back", "barrier_wake(op)", "129"),
    ("thread_sync_extra", "standalone.rs", "park_gate", "park(a, op,", "park(a, op + 1,"),
    ("thread_sync_extra", "standalone.rs", "give_back", "unpark(a, barrier_wake(op), Tracked(inv), Tracked(share))",
     "Tracked(no_share(inv.constant().lock.book))"),
    ("thread_sync_extra", "standalone.rs", "meet", "gate_lock(&b.gate, op,", "gate_lock(&b.gate, 128,"),
    # A thread sleeps, or goes away, with the gate.
    ("thread_sync_extra", "standalone.rs", "meet", """        let Tracked(rest) = gate_unlock(&b.gate, op, Tracked(inv), Tracked(held), Tracked(got), Tracked(eyes));
        proof { mine = Some(rest); }
""", ""),
    ("thread_sync_extra", "standalone.rs", "meet", "let Tracked(mine) = gate_unlock(&b.gate, op, Tracked(inv), Tracked(mine.tracked_unwrap()), Tracked(desk), Tracked(eyes));",
     "let tracked mine = mine.tracked_unwrap();"),
    # A round begins before all have left the last one, or with the wrong counts.
    ("thread_sync_extra", "standalone.rs", "meet", "if n == 0 {", "if n != 0 {"),
    ("thread_sync_extra", "standalone.rs", "register", "if serial {", "if !serial {"),
    ("thread_sync_extra", "standalone.rs", "told", "{if op==0 {", "{if op!=0 {"),
    ("thread_sync_extra", "standalone.rs", "register", "&b.arrived, next,", "&b.arrived, leaving,"),
    ("thread_sync_extra", "standalone.rs", "register", "&b.leaving, leaving,", "&b.leaving, limit,"),
    ("thread_sync_extra", "standalone.rs", "register", "&b.entering, leaving,", "&b.entering, limit,"),
    ("thread_sync_extra", "standalone.rs", "register", "&b.phase, turned,", "&b.phase, phase,"),
    # A thread leaves before the round is full, or twice.
    ("thread_sync_extra", "standalone.rs", "await_turn", "if now != phase {", "if now == phase {"),
    ("thread_sync_extra", "standalone.rs", "destroy_count", "if left == 0 { on_destroy_zero", "if left != 0 { on_destroy_zero"),
    ("thread_sync_extra", "standalone.rs", "wake", "kernel_wake(a, op, i32::MAX as u32,", "kernel_wake(a, 129, i32::MAX as u32,"),
    ("thread_sync_extra", "standalone.rs", "meet", "if !serial {", "if serial {"),
    ("thread_sync_extra", "standalone.rs", "depart", "if op == 0 {\n        let Tracked(mine)", "if op != 0 {\n        let Tracked(mine)"),
    ("thread_sync_extra", "standalone.rs", "depart", "        let Tracked(_call) = vm::leave(Tracked(guest.tracked_unwrap()), Tracked(eyes));\n",
     "        let Tracked(_call) = vm::leave(Tracked(guest.tracked_unwrap()), Tracked(eyes));\n" * 2),
    # The count of the threads that use shared memory.
    ("velc-lock", VM, "leave", "if old == 1 {", "if old == 2 {"),
    ("velc-lock", VM, "tell", "if n != 0 {", "if n == 0 {"),
    ("velc-lock", VM, "tell", "i32::MAX as u32", "1"),
    ("velc-lock", VM, "tell", "kernel_wake(inside, 129,", "kernel_wake(inside, 1,"),
    ("velc-lock", VM, "wait", "if n != 0 {", "if n == 0 {"),
    ("velc-lock", VM, "wait_for", "if n == 0 {", "if n <= 1 {"),
    ("velc-lock", VM, "rest", "inside, 128, n,", "inside, 0, n,"),
    ("velc-lock", VM, "enter", "Tracked(&mut c.inside)", "Tracked(&mut c.waiting)"),
    # Who left is not inside any more.
    ("velc-lock", VM, None, "", """fn twice(Tracked(guest): Tracked<Guest>, Tracked(eyes): Tracked<&mut Eyes>)
    requires guest.id() == names().guests,
{
    let _ = leave(Tracked(guest), Tracked(eyes));
    let _ = leave(Tracked(guest), Tracked(eyes));
}"""),
    ("thread_sync_extra", "standalone.rs", None, "", """fn go_twice(b: &Barrier, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(rounds): Tracked<&Rounds>,
    Tracked(stay): Tracked<(Place, Inner)>, Tracked(one): Tracked<Present>, Tracked(two): Tracked<Present>, Tracked(eyes): Tracked<&mut Eyes>)
    requires
        turns(b, rounds, inv), op == gate_flag(b.limit_minus_one), stays(stay.0, stay.1, rounds.constant()), stay.0.value().go,
        calls(one), calls(two), moored(*old(eyes)),
{
    depart(b, op, Tracked(inv), Tracked(rounds), Tracked(stay), Tracked(one), Tracked(eyes));
    depart(b, op, Tracked(inv), Tracked(rounds), Tracked(stay), Tracked(two), Tracked(eyes));
}"""),
    ("thread_sync_extra", "standalone.rs", "barrier_limit", "init_limit(count) {Some(n+attr)}", "init_limit(count) {Some(attr)}"),
    # A load need not be the latest value, and a count has to be more than 0.
    ("thread_sync_extra", "standalone.rs", None, "", """fn latest(a: &AtomicU32, Tracked(p): Tracked<&proof::word::Permission>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires p.id() == unsigned::id(a),
    ensures r == rounds::last(*p),
{
    read(a, Acquire, Tracked(p), Tracked(eyes)).0
}"""),
    ("thread_sync_extra", "standalone.rs", None, "", """fn below(a: &AtomicU32, Tracked(p): Tracked<&mut proof::word::Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires old(p).id() == unsigned::id(a),
{
    subtract_one(a, AcqRel, Tracked(p), Tracked(eyes));
}"""),
    # A store of a thread that need not have seen the last one.
    ("thread_sync_extra", "standalone.rs", None, "", """fn beside(a: &AtomicU32, Tracked(p): Tracked<&mut proof::word::Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires old(p).id() == unsigned::id(a),
{
    write(a, 1, Release, Tracked(p), Tracked(eyes));
}"""),
    # The same with two words, as in x=1; y=2 beside y=1; x=2. And a store that panics.
    ("thread_sync_extra", "standalone.rs", None, "", """fn crossed(x: &AtomicU32, y: &AtomicU32, Tracked(p): Tracked<&mut proof::word::Permission>,
    Tracked(q): Tracked<&mut proof::word::Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires
        old(p).id() == unsigned::id(x), old(q).id() == unsigned::id(y), old(p).id() != old(q).id(),
        old(eyes).sees(old(p).id()) >= proof::word::log(*old(p)).len() - 1,
{
    write(x, 1, Release, Tracked(p), Tracked(eyes));
    write(y, 2, Release, Tracked(q), Tracked(eyes));
}"""),
    ("thread_sync_extra", "standalone.rs", None, "", """fn late(a: &AtomicU32, Tracked(p): Tracked<&mut proof::word::Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires old(p).id() == unsigned::id(a), old(eyes).sees(old(p).id()) >= proof::word::log(*old(p)).len() - 1,
{
    write(a, 1, Acquire, Tracked(p), Tracked(eyes));
}"""),
    # Steps on two words that the machine may show to others or to the kernel the other way
    # around: each part of `ready`, and where an order got weaker.
    *(("thread_sync_extra", "standalone.rs", None, "", """fn overtaken(x: &AtomicU32, y: &AtomicU32, Tracked(p): Tracked<&mut proof::word::Permission>,
    Tracked(q): Tracked<&mut proof::word::Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires
        old(p).id() == unsigned::id(x), old(q).id() == unsigned::id(y), old(p).id() != old(q).id(), moored(*old(eyes)), old(p).value() > 0,
{
    STEP;
}""".replace("STEP", step)) for step in (
        "let _ = seen::exchange(x, 0, 1, Relaxed, Tracked(p), Tracked(eyes))",
        "let _ = seen::exchange_weak(x, 0, 1, Relaxed, Tracked(p), Tracked(eyes))",
        "let _ = seen::exchange(x, 1, 2, Acquire, Tracked(p), Tracked(eyes))",
        "let _ = seen::exchange_weak(x, 1, 2, Acquire, Tracked(p), Tracked(eyes))",
        "let _ = seen::swap(x, 1, Acquire, Tracked(p), Tracked(eyes))",
        "let _ = subtract_one(x, Acquire, Tracked(p), Tracked(eyes))",
        "let _ = read(x, Relaxed, Tracked(&*p), Tracked(eyes)); let _ = seen::exchange(y, 0, 1, Acquire, Tracked(q), Tracked(eyes))",
        "let _ = read(x, Relaxed, Tracked(&*p), Tracked(eyes)); let _ = seen::exchange_weak(y, 0, 1, Acquire, Tracked(q), Tracked(eyes))",
    )),
    # The kernel puts a thread to sleep although the word has changed.
    *(("thread_sync_extra", "standalone.rs", None, "", FALSE["late_sleep"].replace("BEFORE", before).replace("FIRST", first).replace("SECOND", second))
      for before, first, second in (("0", "Acquire", "Acquire"), ("2", "Acquire", "Release"), ("2", "SeqCst", "Relaxed"))),
    ("thread_sync_extra", "standalone.rs", "depart", "&b.entering, AcqRel,", "&b.entering, Relaxed,"),
    ("wait", "normal.rs", "uncount", "&m.waiters, SeqCst,", "&m.waiters, Relaxed,"),
    # The words of a condition: what comes before the next write to the gate, and the
    # order in which a thread gives up memory.
    ("wait", "cond.rs", "wait_in_list", "LEAVING, AcqRel,", "LEAVING, Relaxed,"),
    ("wait", "cond.rs", "ring", "ready, 0, Release", "ready, 0, Relaxed"),
    ("wait", "cond.rs", "count_out", "left, AcqRel", "left, Acquire"),
    ("wait", "cond.rs", "await_leavers", "at, AcqRel", "at, Release"),
    ("wait", "normal.rs", "let_go", "swap_at(p, Release,", "swap_at(p, Acquire,"),
    ("wait", "normal.rs", "let_go", "    let old;", "    let p: *mut Mutex = core::ptr::null_mut(); let old;"),
    ("wait", "normal.rs", "lock", "Owner { share, base }, last", "Owner { share, base }, last: None"),
    # The initial state is also free and uncounted, but it is not the state at destruction.
    ("wait", "mutex_state.rs", "record_end", "s.history.remember(s.history.all().len() - 1)",
     "s.history.remember(if s.held.value() == 0 && s.waiters.value() == 0 { 0int } else { s.history.all().len() - 1 })"),
    ("wait", "mutex_state.rs", "record_end", "if s.held.value() == 0 && s.waiters.value() == 0 {",
     "if s.held.value() == 0 && s.waiters.value() == 0 && s.history.now().one == 0 {"),
    # The next round need not see that the last one wrote to `entering`.
    ("thread_sync_extra", "standalone.rs", "count_left", "&b.leaving, Acquire,", "&b.leaving, Relaxed,"),
    ("thread_sync_extra", "standalone.rs", "depart", "&b.leaving, AcqRel,", "&b.leaving, Acquire,"),
    # What a thread has seen goes to another one without a release and an acquire: by the
    # orders of the gate, or in an invariant.
    ("thread_sync_extra", "standalone.rs", "enter", "a, 0, want, Acquire", "a, 0, want, Relaxed"),
    ("thread_sync_extra", "standalone.rs", "give_back", "a, 0, Release", "a, 0, Relaxed"),
    ("thread_sync_extra", "standalone.rs", None, "", EYES_IN_INVARIANT),
    ("wait", "normal.rs", None, "", EYES_IN_INVARIANT),
    ("wait", "normal.rs", None, "", EYES_BESIDE_POINTERS),
    ("wait", "robust.rs", None, "", FALSE["many_threads"]),
    *(("velc-lock", "seen.rs", None, "", FALSE["load_buffering"].replace("ORDER", order)) for order in ("Relaxed", "Acquire")),
    # A store that others see late, with each pair of orders for which AArch64 does that.
    *(("velc-lock", "seen.rs", None, "", FALSE["plain_store"].replace("FIRST", first).replace("SECOND", second))
      for first, second in (("Relaxed", "Relaxed"), ("Relaxed", "Acquire"), ("Release", "Relaxed"))),
    ("thread_sync_extra", "standalone.rs", None, "", STORED_TWICE),
    # A load whose value the thread knew before is late all the same.
    ("velc-lock", "seen.rs", None, "", FALSE["late_load"]),
    ("velc-lock", "threads.rs", "sample", "word == THREADED, Tracked(", "word != THREADED, Tracked("),
    ("velc-lock", "locked.rs", "if_alone", "if threaded {", "if !threaded {"),
    ("thread_sync_extra", "standalone.rs", "register", "&b.arrived, next, Release", "&b.arrived, next, Relaxed"),
    ("thread_sync_extra", "standalone.rs", "register", "&b.leaving, leaving, Release", "&b.leaving, leaving, Relaxed"),
    ("thread_sync_extra", "standalone.rs", "register", "&b.entering, leaving, Release", "&b.entering, leaving, Relaxed"),
    ("thread_sync_extra", "standalone.rs", "register", "&b.phase, turned, Release", "&b.phase, turned, Relaxed"),
    # A desk of another time, and two desks for one gate.
    ("thread_sync_extra", "standalone.rs", "meet", "        let Tracked(rest) = gate_unlock(&b.gate, op, Tracked(inv), Tracked(held), Tracked(got), Tracked(eyes));",
     """        let Tracked(new) = unsafe { seen::comer() };
        let tracked mut new = new.body.eyes;
        let Tracked(rest) = gate_unlock(&b.gate, op, Tracked(inv), Tracked(held), Tracked(got), Tracked(&mut new));"""),
    ("thread_sync_extra", "standalone.rs", None, "", """fn both(b: &Barrier, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(share): Tracked<Share>, Tracked(desk): Tracked<Desk>,
    Tracked(eyes): Tracked<&mut Eyes>)
    requires
        guards(&b.gate, inv, op as int), holds(share, inv, owner()), op == 0 || op == 128,
        rests(desk, inv.constant().rounds, seen_by(*old(eyes), inv.constant().rounds)),
{
    let _ = gate_unlock(&b.gate, op, Tracked(inv), Tracked(share), Tracked(desk), Tracked(eyes));
    let _ = gate_unlock(&b.gate, op, Tracked(inv), Tracked(share), Tracked(desk), Tracked(eyes));
}"""),
    # An owner comes back twice from C, or without a reason.
    ("thread_sync_extra", "standalone.rs", None, "", """fn twice(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    requires of_crowd(a, inv, once_meaning(), 128), owns(share, inv, writer()),
{
    give_up_once(a, Tracked(inv), Tracked(share));
    give_up_once(a, Tracked(inv), Tracked(share));
}"""),
    ("thread_sync_extra", "standalone.rs", None, "", """fn stranger(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>)
    requires of_crowd(a, inv, once_meaning(), 128),
{
    give_up_once(a, Tracked(inv), arrive_in_crowd(Tracked(inv)));
}"""),
    ("thread_sync_extra", "standalone.rs", None, "", """fn spin_twice(a: &AtomicU32, Tracked(inv): Tracked<&Spin>, Tracked(holder): Tracked<Holder>,
    one: Tracked<Comer>, two: Tracked<Comer>)
    requires
        spins(a, inv), has_spin(holder, one@.body.eyes, inv), has_spin(holder, two@.body.eyes, inv), came(one@), came(two@),
{
    spin_give_back(a, Tracked(inv), Tracked(holder), one);
    spin_give_back(a, Tracked(inv), Tracked(holder), two);
}"""),
    # "Done" without a release, and evidence from a value that a relaxed exchange wrote.
    ("thread_sync_extra", "standalone.rs", "leave_once", "swap(a, new, Release,", "swap(a, new, Relaxed,"),
    ("thread_sync_extra", "standalone.rs", None, "", """fn announced(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>) -> (r: (u32, Tracked<Past<Crowd>>))
    requires of_crowd(a, inv, once_meaning(), 128),
    ensures r.0 == 3 ==> r.1@.id() == inv.constant().history && r.1@.state().now.mark,
{
    let s;
    let tracked past;
    let tracked mut receipt = ReleaseRead::empty();
    open_atomic_invariant!(inv => c => {
        s = unsigned::recalled(a, Tracked(&c.word), #[cfg(verus_keep_ghost)] { velc_lock::word_transfer!(receipt) });
        proof { past = if s == 3 { recall(&c, inv.constant(), 3) } else { c.history.remember(0) }; }
    });
    (s, Tracked(past))
}"""),
    # The function of the caller runs in a thread that was not chosen, or that has the
    # share of another control.
    ("thread_sync_extra", "standalone.rs", None, "", """fn not_chosen(p: *mut AtomicU32, init: Init)
    requires seated(p, 4),
{
    let (once, Tracked(inv)) = unsafe { live_once(p) };
    let Tracked(share) = arrive_in_crowd(Tracked(inv));
    let _ = unsafe { call(p, init, Tracked(inv), Tracked(share)) };
}"""),
    ("thread_sync_extra", "standalone.rs", None, "", """fn elsewhere(p: *mut AtomicU32, q: *mut AtomicU32, init: Init, Tracked(share): Tracked<Share>, Tracked(inv): Tracked<&SharedCrowd>)
    requires controls(p, inv), owns(share, inv, writer()),
{
    let _ = unsafe { call(q, init, Tracked(inv), Tracked(share)) };
}"""),
    # A control, a lock or a barrier at null or at an odd place.
    ("thread_sync_extra", "standalone.rs", "__pthread_once", "    requires seated(p, 4),\n", ""),
    ("thread_sync_extra", "standalone.rs", "pthread_spin_lock", "    requires seated(p, 4),\n", "    requires p@.addr != 0,\n"),
    ("thread_sync_extra", "standalone.rs", "pthread_barrier_wait", "    requires seated(p, 8),\n", "    requires seated(p, 4),\n"),
    ("thread_sync_extra", "standalone.rs", "run_once", "Tracked(inv), Tracked(share));\n        proof { _mine = rest;", "Tracked(inv), arrive_in_crowd(Tracked(inv)));\n        proof { _mine = rest;"),
    ("thread_sync_extra", "standalone.rs", "pthread_spin_lock", "let Tracked(_holder) = spin_wait(a, Tracked(inv), Tracked(&mut eyes));",
     "let Tracked(got) = spin_try(a, Tracked(inv), Tracked(&mut eyes)).1; let tracked _holder = got.tracked_unwrap();"),
    ("thread_sync_extra", "standalone.rs", "pthread_spin_trylock", "told_spin(got,", "told_spin(!got,"),
    ("thread_sync_extra", "standalone.rs", "pthread_spin_init", "ptr_mut_write(p, Tracked(slot), 0);", "ptr_mut_write(p, Tracked(slot), 16);"),
    ("thread_sync_extra", "standalone.rs", "pthread_spin_destroy", "{\n    0\n}", "{\n    16\n}"),
    ("thread_sync_extra", "standalone.rs", "pthread_barrier_init", "[0, 0, limit, 0, 0, 0, 0, 0]", "[0, limit, 0, 0, 0, 0, 0, 0]"),
    ("thread_sync_extra", "standalone.rs", "pthread_barrier_init", "return 22;", "return 0;"),
    ("thread_sync_extra", "standalone.rs", "pthread_spin_unlock", "holder, comer);\n    0", "holder, comer);\n    1"),
    ("thread_sync_extra", "standalone.rs", "spin_give_back", "a, 0, Release", "a, TAKEN, Release"),
    # The owner gives back what it did not see itself take.
    ("thread_sync_extra", "standalone.rs", "spin_wait", "            if got.is_ok() {", "            if got.is_ok() {\n let Tracked(new) = unsafe { seen::comer() }; proof { *eyes = new.body.eyes; }"),
    ("thread_sync_extra", "standalone.rs", "begin_once", "a, 0, 1, Acquire", "a, 1, 1, Acquire"),
    ("thread_sync_extra", "standalone.rs", "begin_once", "a, 0, 1, Acquire", "a, 0, 1, Relaxed"),
    ("thread_sync_extra", "standalone.rs", "begin_once", "return (false, Tracked(mine),", "return (true, Tracked(mine),"),
    # It returns while another thread is still in the function.
    ("thread_sync_extra", "standalone.rs", "begin_once", "if finished {", "if finished || waiting {"),
    ("thread_sync_extra", "standalone.rs", "begin_once", "wait_in_crowd(a, 128, 3,", "wait_in_crowd(a, 128, 1,"),
    ("thread_sync_extra", "standalone.rs", "begin_once", "wait_in_crowd(a, 128, 3,", "wait_in_crowd(a, 0, 3,"),
    ("thread_sync_extra", "standalone.rs", "end_once", "if once_notify(old)", "if !once_notify(old)"),
    ("thread_sync_extra", "standalone.rs", "wake_waiters", "wake_crowd(a, 129,", "wake_crowd(a, 1,"),
    ("thread_sync_extra", "standalone.rs", "end_once", "if once_notify(old)", "if once_notify(old) && completed"),
    ("thread_sync_extra", "standalone.rs", "leave_once", "once_restore(completed)", "once_restore(!completed)"),
    ("thread_sync_extra", "standalone.rs", "run_once", "end_once(once, true,", "end_once(once, false,"),
    ("thread_sync_extra", "standalone.rs", "run_once", "if chosen {", "if !chosen {"),
    ("thread_sync_extra", "standalone.rs", "__pthread_once", "if once_state(s).0 {", "if once_state(s).1 {"),
    ("thread_sync_extra", "standalone.rs", "give_up_once", "let (Tracked(_share), _) = end_once(a, false, Tracked(inv), Tracked(share));",
     "let Tracked(_share): Tracked<Share> = Tracked(share);"),
    ("wait", "gate.rs", "turn", "lock_handoff(1, resumed)", "lock_handoff(1, false)"),
    ("wait", "gate.rs", "turn", "park(self.gate, 128,", "park(self.gate, 0,"),
    ("wait", "gate.rs", "turn", "let order = Acquire;", "let order = Relaxed;"),
    ("wait", "gate.rs", "turn", "self.gate, seen, expected,", "self.gate, seen, seen,"),
    ("wait", "gate.rs", "unlock", "if unlock_wakes(old)", "if !unlock_wakes(old)"),
    ("wait", "gate.rs", "unlock", "unpark(gate, Tracked(inv), Tracked(share))", "Tracked(no_share(inv.constant().lock.book))"),
    ("wait", "gate.rs", "unlock", "let order = Release;", "let order = Relaxed;"),
    ("wait", "gate.rs", "unpark", "kernel_wake(gate, 129,", "kernel_wake(gate, 1,"),
    # A waiter sees an open door that is not open, or sleeps where nobody wakes it.
    ("wait", "cond.rs", "turn", "        if seen == 0 {\n            return", "        if seen != 0 {\n            return"),
    ("wait", "cond.rs", "turn", "if ends { 393 } else { 128 }", "if ends { 265 } else { 0 }"),
    # A waiter that was signaled uses the condition, or returns before its node is free.
    ("wait", "cond.rs", "wait_in_list", "state, WAITING, LEAVING, AcqRel", "state, SIGNALED, LEAVING, AcqRel"),
    ("wait", "cond.rs", "wait_in_list", "    if got.is_ok() {\n        let tracked Prize", "    if got.is_err() {\n        let tracked Prize"),
    ("wait", "cond.rs", "wait_in_list", "let Tracked(given) = withdraw(gate, head, tail, node, Tracked(inv), Tracked(member), Tracked(&mut eyes));",
     "let Tracked(given): Tracked<Gift> = Tracked(proof_from_false());"),
    ("wait", "cond.rs", "wait_in_list", "word: ready, until: ptr::null()", "word: ready, until"),
    ("wait", "cond.rs", "withdraw", "if left.addr() == 0 {", "if left.addr() != 0 {"),
    ("wait", "cond.rs", "withdraw", "let Tracked(_part) = count_out(left, Tracked(bell), Tracked(part));", "let Tracked(_part): Tracked<Share> = Tracked(part);"),
    ("wait", "cond.rs", "count_out", "if old == 1 {", "if old == 2 {"),
    ("wait", "cond.rs", "join", "unsafe { enqueue(head, tail, node, Tracked(&mut content.list), Tracked(links)) };", ""),
    # A signal passes over a waiter, forgets one, or does not wait for one that leaves.
    ("wait", "cond.rs", "choose_waiters", "            rest -= 1;\n", ""),
    ("wait", "cond.rs", "choose_waiters", "            leaving = true;\n", ""),
    ("wait", "cond.rs", "choose_waiters", "word, WAITING, SIGNALED,", "word, LEAVING, SIGNALED,"),
    ("wait", "cond.rs", "choose_waiters", "            set_left(node, at, Tracked(&mut own));\n", ""),
    ("wait", "cond.rs", "choose_waiters", "                add_one(left, Tracked(&mut c.word), Tracked(eyes));\n", ""),
    ("wait", "cond.rs", "notify", "= if leaving {", "= if !leaving {"),
    # The memory of a waiter: put at an older write, put aside only after the store that opens
    # the door, and taken with the receipt of the first write.
    ("wait", "cond.rs", "ring", "given.publish(&*eyes, c.word)", "given.publish(&*eyes, before.word)"),
    ("wait", "cond.rs", "ring", """    let tracked given = Staged::stage(given, &*eyes);
    let tracked mut open = None;
    open_atomic_invariant!(inv => c => {
        proof { share = on_use(&mut c, share, inv.constant(), part()); }
        let ghost before = c;
        store_at(ready, 0, Release, Tracked(c.room.tracked_borrow()), Tracked(&mut c.word), Tracked(eyes));
        proof {
            let tracked opened""", """    let tracked mut open = None;
    open_atomic_invariant!(inv => c => {
        proof { share = on_use(&mut c, share, inv.constant(), part()); }
        let ghost before = c;
        store_at(ready, 0, Release, Tracked(c.room.tracked_borrow()), Tracked(&mut c.word), Tracked(eyes));
        proof {
            let tracked given = Staged::stage(given, &*eyes);
            let tracked opened"""),
    ("wait", "cond_state.rs", "on_open", "receipt.found()->0.index == 1", "receipt.found()->0.index == 0"),
    ("wait", "cond.rs", "ring", "store_at(ready, 0,", "store_at(ready, 1,"),
    # A waiter begins with an open door.
    ("wait", "standalone.rs", "const", "const SHUT: u32 = 1;", "const SHUT: u32 = 0;"),
    # A second store may come before the first.
    ("wait", "cond.rs", None, "", """fn again(p: *mut AtomicU32, Tracked(room): Tracked<&PointsTo<AtomicU32>>, Tracked(w): Tracked<&mut Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires room.ptr() == p, room.is_init(), unsigned::id(&room.value()) == old(w).id(), log(*old(w)).len() == 1,
{
    store_at(p, 1, Release, Tracked(room), Tracked(w), Tracked(eyes));
    store_at(p, 2, Release, Tracked(room), Tracked(w), Tracked(eyes));
}"""),
    ("wait", "cond.rs", "ring", "wake(at, Tracked(inv), Tracked(share))", "Tracked(share)"),
    ("wait", "cond.rs", "wake", "kernel_wake(at, 129, 1,", "kernel_wake(at, 129, 0,"),
    ("wait", "cond.rs", "wake", "kernel_wake(at, 129, 1,", "kernel_wake(at, 1, 1,"),
    ("wait", "cond.rs", "ring_all", "        if node.addr() == 0 {\n            break;\n        }\n", "        if node.addr() != 0 {\n            break;\n        }\n"),
    ("wait", "cond.rs", "ring_all", "let (Tracked(_part), Tracked(open)) = ring(ready, Tracked(bell), Tracked(part), Tracked(given), Tracked(eyes));",
     "let (Tracked(_part), Tracked(open)): (Tracked<Share>, Tracked<Past<Door>>) = (Tracked(part), Tracked(proof_from_false()));"),
    ("wait", "queue.rs", "set_left", "Links { prev, next, left }", "Links { prev, next, left: core::ptr::null_mut() }"),
    ("wait", "queue.rs", "enqueue", "Links { prev: last, next", "Links { prev: core::ptr::null_mut(), next"),
    ("wait", "queue.rs", "enqueue", "if last as usize == 0", "if last as usize != 0"),
    ("wait", "queue.rs", "unlink", "ptr_mut_write(tail, Tracked(&mut q.tail), prev);", ""),
    ("wait", "queue.rs", "unlink", "set_prev(next, prev,", "set_prev(next, node,"),
    ("wait", "queue.rs", "take_first", "if node as usize != 0 {", "if node as usize == 0 {"),
    ("wait", "normal.rs", "attempt", "held, 0, want,", "held, want, want,"),
    ("wait", "normal.rs", "sleep", "held, seen, expected,", "held, seen, seen,"),
    ("wait", "normal.rs", "wait_for", "if !wait_retry(code) {", "if code != 11 {"),
    # The thread sleeps on a word without the mark, or where no wakeup reaches it.
    ("wait", "normal.rs", "sleep", "park(&m.held, expected,", "park(&m.held, expected ^ 1,"),
    ("wait", "normal.rs", "sleep", "until, shared, Tracked(inv), Tracked(mine), Tracked(&seat));", "until, !shared, Tracked(inv), Tracked(mine), Tracked(&seat));"),
    ("wait", "normal.rs", "park", "futex_op(futex_wait_op(until.addr() != 0, 0), shared)", "futex_op(futex_wait_op(until.addr() != 0, 0), false)"),
    ("wait", "normal.rs", "park", "futex_op(futex_wait_op(until.addr() != 0, 0), shared)", "futex_op(futex_wait_op(true, 1), shared)"),
    # A clock that the kernel cannot wait for needs the time that is left.
    ("wait", "standalone.rs", "futex_wait_op", "if !timed || clock>1 {128}", "if !timed {128}"),
    ("wait", "standalone.rs", "time_left", "if passed(sec,ns,now,now_ns) {return None;}", ""),
    ("wait", "standalone.rs", "time_left", "(whole-1,ns-now_ns+1000000000)", "(whole,ns-now_ns+1000000000)"),
    ("wait", "standalone.rs", "time_left", "}else{Some((whole,ns-now_ns))}", "}else{Some((whole,now_ns-ns))}"),
    ("wait", "normal.rs", "unpark", "futex_op(129, shared)", "129"),
    ("wait", "normal.rs", "unpark", "        kernel_wake(at, op, 1, Tracked(&mut c.queue));\n", ""),
    ("wait", "normal.rs", "unlock", "unpark(at, shared, Tracked(inv), Tracked(share))", "unpark(at, false, Tracked(inv), Tracked(share))"),
    ("wait", "normal.rs", "unlock", "let Tracked(_rest) = if let Some(at) = wake {\n        unpark(at, shared, Tracked(inv), Tracked(share))\n    } else { Tracked(share) };",
     "let Tracked(_rest): Tracked<Share> = Tracked(share);"),
    ("wait", "normal.rs", "give_back", "{ Some(at) } else { None }", "{ None } else { None }"),
    ("wait", "normal.rs", "finish", "unpark(at, false, inv, share)", "unpark(at, true, inv, share)"),
    ("wait", "normal.rs", "finish", "let Tracked(rest) = unpark(at, false, inv, share);", "let Tracked(rest) = share;"),
    ("wait", "normal.rs", "unlock_entry", "if m.kind == 0 {", "if m.kind <= 2 {"),
    ("wait", "normal.rs", "lock", "mutex_type(m.kind);", "(mutex_type(m.kind).0, false);"),
    ("wait", "normal.rs", "unlock", "mutex_type(m.kind);", "(mutex_type(m.kind).0, false);"),
    # The wait is over by a deadline, and C hears that it owns the mutex.
    ("wait", "normal.rs", "wait_for", "return (code, Tracked(mine), Tracked(None));", "return (0, Tracked(mine), Tracked(None));"),
    ("wait", "normal.rs", "get", "Ok(_) => return (0,", "Ok(_) => return (16,"),
    ("wait", "normal.rs", "get", "return (16, Tracked(share)", "return (0, Tracked(share)"),
    ("wait", "normal.rs", "get", "return (35, Tracked(share)", "return (0, Tracked(share)"),
    ("wait", "normal.rs", "unlock", "let (wake, Tracked(share)) = give_back(p, Ghost(shared), Tracked(inv), Tracked(own), Tracked(last), Tracked(&mut body.eyes));",
     "let (wake, Tracked(share)): (Option<usize>, Tracked<Share>) = (None, Tracked(own.share));"),
    ("wait", "standalone.rs", "acquire_private", "if m.kind == 0 {", "if m.kind <= 2 {"),
    ("wait", "standalone.rs", "checked_kind", "kind == 2", "k == 2"),
    ("wait", "standalone.rs", "acquire_plain", "lock(m, kind & !128u32,", "lock(m, 0,"),
    ("wait", "standalone.rs", "acquire_plain", "return Acquisition::Named", "return Acquisition::Plain"),
    ("wait", "standalone.rs", "unlock_answer", "if checked_kind(m.kind) {", "if m.kind == 1 {"),
    ("wait", "standalone.rs", "acquire_plain", "else { Acquisition::Robust }", "else { Acquisition::Inheriting }"),
    ("wait", "standalone.rs", "acquire_plain", "if status != 0 {", "if status == 95 {"),
    # A caller gives the mutex back twice, or one that it does not own.
    ("wait", "normal.rs", "unlock", "let (wake, Tracked(share)) = give_back(p, Ghost(shared), Tracked(inv), Tracked(own), Tracked(last), Tracked(&mut body.eyes));",
     "give_back(p, Ghost(shared), Tracked(inv), Tracked(own), Tracked(last), Tracked(&mut body.eyes)); let (wake, Tracked(share)) = give_back(p, Ghost(shared), Tracked(inv), Tracked(own), Tracked(last), Tracked(&mut body.eyes));"),
    ("wait", "normal.rs", "give_back", "let wake = if exit_wakes(unlock_wakes(old), waiting)",
     "let _ = vstd::raw_ptr::ptr_ref(p, Tracked(last.tracked_borrow())); let wake = if exit_wakes(unlock_wakes(old), waiting)"),
    ("wait", "standalone.rs", "unlock_any", "Some(r) => (r, Tracked(held))", "Some(r) => (r, if r == 0 { Tracked(None) } else { Tracked(held) })"),
    ("wait", "standalone.rs", "mutex_unlock", "requires normal::owner_access(p, right, old(body).eyes), able(*old(body)),", "requires able(*old(body)),"),
    ("wait", "standalone.rs", "unlock_and_stay", "mutex_unlock(p, right,", "mutex_unlock(core::ptr::null_mut(), right,"),
    ("wait", "cond.rs", "wait_in_list", "let_go(m, Tracked(right), mutex_right,", "let_go(core::ptr::null_mut(), Tracked(right), mutex_right,"),
    ("wait", "standalone.rs", "__pthread_mutex_unlock", "normal::allowed(right@, comer@.body, &normal::room(right@, other@).value()),", "true,"),
    ("wait", "standalone.rs", "__pthread_mutex_unlock", "right@ is Err ==> r == 1", "right@ is Err ==> r == 0"),
    ("wait", "normal.rs", "keeps", "return Some(1);", "return Some(0);"),
    ("wait", "normal.rs", "keeps", "return Some(1);", "return None;"),
    ("wait", "standalone.rs", "__pthread_mutex_unlock", ".value().kind == 0 ==> r == 0,", ".value().kind == 0 ==> r != 0,"),
    ("wait", "standalone.rs", "pthread_mutex_init", "return e;", "return 0;"),
    ("wait", "standalone.rs", "init_mutex", "[kind, 0, 0, 0, 0, 0, 0, 0, 0, 0]", "[kind, 1, 0, 0, 0, 0, 0, 0, 0, 0]"),
    ("wait", "c11.rs", "mtx_init", "super::init_mutex(m, flavor(flags),", "super::init_mutex(m, flavor(flags) ^ 1,"),
    ("wait", "standalone.rs", "pthread_mutex_destroy", "ensures r == 0,", "ensures r != 0,"),
    ("wait", "standalone.rs", "pthread_mutex_destroy", "normal::destroy(Tracked(end));", ""),
    ("wait", "c11.rs", "mtx_destroy", "super::normal::destroy(Tracked(end));", ""),
    ("wait", "c11.rs", "mtx_unlock", "requires super::came(comer@),", "requires true,"),
    ("wait", "standalone.rs", "unlock_answer", "if m.kind & 12 != 0 {", "if m.kind & 8 != 0 {"),
    ("wait", "standalone.rs", "unlock_special", "kind & 8 != 0 {\n        robust", "kind & 8 == 0 {\n        robust"),
    ("wait", "standalone.rs", "unlock_special", "kind & 4 == 0 {\n        pi", "kind & 4 != 0 {\n        pi"),
    ("wait", "standalone.rs", "unlock_answer", "if status != 0 {", "if status == 95 {"),
    # A thread that is not the owner, or that has one more lock of a recursive mutex.
    ("wait", "robust.rs", "release_listed", "if !owned(old, me) {", "if old == 0 {"),
    ("wait", "robust.rs", "release_listed", "        return 0;\n", ""),
    ("wait", "robust.rs", "release_listed", "if !owned(old, me) {", "if !inherits && !owned(old, me) {"),
    ("wait", "robust.rs", "release_listed", "if kind == 1 {", "if kind == 2 {"),
    ("wait", "robust.rs", "unlock", "release_listed(m, false,", "release_listed(m, true,"),
    ("wait", "robust.rs", "unlock_inheriting", "release_listed(m, true,", "release_listed(m, false,"),
    ("wait", "robust.rs", "release_listed", "    if inherits {\n", "    if !inherits {\n"),
    ("wait", "pi.rs", "unlock", "if !owned(old, me) {", "if old == 0 {"),
    ("wait", "pi.rs", "unlock", "if kind == 1 {", "if kind == 2 {"),
    ("wait", "pi.rs", "unlock", "        owner::keep(m, n, Relaxed, Tracked(&mut l));\n        proof { body.hand = Some(l.rest(m)); }\n        return 0;\n",
     "        owner::keep(m, n, Relaxed, Tracked(&mut l));\n"),
    ("wait", "pi.rs", "unlock", "    forget(m, Tracked(&mut l));\n", ""),
    # From a review: the unlock ends before it has done all, and says that it has. The contracts before
    # accepted these.
    ("wait", "robust.rs", "release_listed", "        tell(target, new, was, waiting, shared, Tracked(&mut l));\n", ""),
    ("wait", "robust.rs", "release_listed", "owner::settle(&h.pending, Tracked(&mut l));\n        tell(", "tell("),
    ("wait", "robust.rs", "release_listed", "        owner::keep(m, n, SeqCst, Tracked(&mut l));\n", ""),
    ("wait", "robust.rs", "release_listed", "    let waiting = owner::waiting(m, Tracked(&mut l));", "    let waiting = 0;"),
    ("wait", "robust.rs", "release_listed", "    let h = own_list();",
     "    if old < 0x8000_0000 {\n        proof { body.hand = Some(l.rest(m)); }\n        return 0;\n    }\n    let h = own_list();"),
    ("wait", "robust.rs", "release_listed", "owner::settle(&h.pending, Tracked(&mut l));\n    } else {", "\n    } else {"),
    ("wait", "robust.rs", "release_listed", "owner::keep(m, n, SeqCst, Tracked(&mut l));", "if !inherits { owner::keep(m, n, SeqCst, Tracked(&mut l)); }"),
    ("wait", "pi.rs", "unlock", "let r = if owner::leave_plain(m, me, Tracked(&mut l)) { 0 } else { hand_over(m, shared, Tracked(&mut l)) };", "let r = 0;"),
    ("wait", "pi.rs", "unlock", "        owner::keep(m, n, Relaxed, Tracked(&mut l));\n", ""),
    ("wait", "normal.rs", "keeps", "            owner::keep(m, n, Relaxed, Tracked(&mut l));\n", ""),
    ("wait", "normal.rs", "keeps", "        forget(m, Tracked(&mut l));\n", ""),
    # The count of a recursive mutex is one less, and not another number.
    ("wait", "normal.rs", "keeps", "owner::keep(m, n, Relaxed,", "owner::keep(m, 0, Relaxed,"),
    # Nobody repaired the state, and the next owner does not hear of it, or not all.
    ("wait", "robust.rs", "release_listed", "let new = release_word(old);", "let new = 0;"),
    ("wait", "robust.rs", "release_listed", "if new != 0 {", "if new == 0 {"),
    # A mutex that the thread does not own, one that it gave back before, and one of two.
    ("wait", "robust.rs", None, "", """fn stranger(h: &Head, m: &Mutex, Tracked(hand): Tracked<seen::Hand>, guest: &Guest)
    requires stays(*guest, m.kind & 128 != 0),
{
    let (_, Tracked(l)) = owner::look(m, SeqCst, Tracked(hand));
    let tracked mut l = l;
    announce(h, m, Tracked(&mut l), guest);
}"""),
    ("wait", "robust.rs", None, "", """fn twice(m: &Mutex, Tracked(l): Tracked<Look>)
    requires owner::about(l, m), l.found().stage is Announced, l.found().old == 0, l.found().waiting is Some,
{
    let tracked mut l = l;
    let _ = owner::give(m, 0, Tracked(&mut l));
    let _ = owner::give(m, 0, Tracked(&mut l));
}"""),
    ("wait", "robust.rs", None, "", """fn another(h: &Head, m: &Mutex, other: &Mutex, Tracked(l): Tracked<Look>, guest: &Guest)
    requires owner::may_go(l, m), stays(*guest, other.kind & 128 != 0),
{
    let tracked mut l = l;
    announce(h, other, Tracked(&mut l), guest);
}"""),
    # The evidence goes to another thread.
    ("wait", "robust.rs", None, "", "proof fn sent() { must_send::<Look>(); }\nproof fn must_send<T: Send>() {}"),
    ("wait", "robust.rs", "release_listed", "    let was = owner::give(m, new, Tracked(&mut l));", "    let was = old;"),
    ("wait", "robust.rs", "release_listed", "if kind == 1 { owner::depth(m, SeqCst, Tracked(&mut l)) } else { 0 }", "0"),
    ("wait", "pi.rs", "unlock", "if kind == 1 { owner::depth(m, Relaxed, Tracked(&mut l)) } else { 0 }", "0"),
    ("wait", "normal.rs", "keeps", "if !owned(old, owner::me(Tracked(&l))) {", "if old == 0 {"),
    ("wait", "robust.rs", "tell", "Tracked(l));\n    }", "Tracked(l));\n    } else {\n        call(target, 1, shared, Tracked(l));\n    }"),
    ("wait", "robust.rs", "tell", "if new == INVALID { i32::MAX as u32 } else { 1 }", "1"),
    ("wait", "robust.rs", "tell", "exit_wakes(unlock_wakes(was), waiting)", "unlock_wakes(was)"),
    ("wait", "robust.rs", "release_listed", "unlock_wakes(old) || ", ""),
    # The mappings go, or stay for ever.
    ("wait", "robust.rs", "release_listed", "let (kind, shared) = mutex_type(m.kind);", "let (kind, _) = mutex_type(m.kind); let shared = false;"),
    # What the owner reads need not be the latest count, and says something only with
    # the orders of the code.
    ("wait", "normal.rs", None, "", """fn latest(a: &AtomicU32, Tracked(p): Tracked<&Permission>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires p.id() == unsigned::id(a),
    ensures r == p.value(),
{
    read(a, SeqCst, Tracked(p), Tracked(eyes)).0
}"""),
    ("wait", "normal.rs", "count", "                own = on_sure(&mut c, own, *eyes, inv.constant(), place);", """
                let last = super::proof::word::log(c.waiters).len() - 1;
                own = on_sure(&mut c, own, *eyes, inv.constant(), last);"""),
    ("wait", "normal.rs", "count", "if waiting == 0 {", "if waiting <= 1 {"),
    ("wait", "normal.rs", "attempt", "want, Acquire,", "want, Relaxed,"),
    ("wait", "normal.rs", "sleep", "expected, Release,", "expected, Relaxed,"),
    # One more than the word can hold.
    ("wait", "normal.rs", None, "", """fn wrap(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>, Tracked(eyes): Tracked<&mut Eyes>)
    requires old(p).id() == unsigned::id(a),
{
    let tracked mut transfer = super::proof::view::Transfer::<super::proof::Storage>::prepare(None);
    unsigned::swap(a, 0xffff_ffff, SeqCst, Tracked(p), #[cfg(verus_keep_ghost)] { velc_lock::word_transfer!(transfer) });
    add_one(a, Tracked(p), Tracked(eyes));
}"""),
    ("wait", "normal.rs", "count_in", "        proof { on_come(&c, &mut who, inv.constant()); }\n", ""),
    ("wait", "cond.rs", "choose_waiters", """            proof { few(leavers, content, &mut who); }
            let tracked mut fee = None;
            open_atomic_invariant!(bell => c => {
                proof { part_of = on_use(&mut c, part_of, bell.constant(), mine_of(!leaving)); }
                proof { c.many.agree(&tally); }
                let ghost before = c;
                add_one(left, Tracked(&mut c.word), Tracked(eyes));
""", """            let tracked mut fee = None;
            open_atomic_invariant!(bell => c => {
                proof { part_of = on_use(&mut c, part_of, bell.constant(), mine_of(!leaving)); }
                proof { c.many.agree(&tally); }
                let ghost before = c;
                add_one(left, Tracked(&mut c.word), Tracked(eyes));
                proof { assume(false); }
"""),
    # A futex call for the other line of the kernel.
    ("wait", "cond.rs", None, "", """fn wake_shared(at: usize, Tracked(line): Tracked<&mut Queue>)
    requires old(line)@.at == word_at(at), old(line)@.flag == 0,
    ensures final(line)@.asleep == 0,
{
    kernel_wake(at, 1, 0x7fff_ffff, Tracked(line));
}"""),
    # A right without a promise of the caller: for another condition, for one that
    # processes share, and once more after the first one ended.
    ("wait", "gate.rs", None, "", """fn two_conditions(a: &Cond, b: &Cond, promise: Tracked<Promise>)
    requires promise@.names() == *a, a.shared == 0, b.shared == 0,
{
    let _ = unsafe { live(b, promise) };
}"""),
    ("wait", "gate.rs", None, "", """fn common(c: &Cond, promise: Tracked<Promise>)
    requires promise@.names() == *c,
{
    let _ = unsafe { live(c, promise) };
}"""),
    ("wait", "gate.rs", None, "", """fn right_again(c: &Cond, promise: Tracked<Promise>)
    requires promise@.names() == *c, c.shared == 0,
{
    let _ = unsafe { live(c, promise) };
    let _ = unsafe { live(c, promise) };
}"""),
    # The count is what tells a thread that took the mutex without the mark.
    ("wait", "normal.rs", "give_back", "exit_wakes(unlock_wakes(old), waiting)", "unlock_wakes(old)"),
    ("wait", "normal.rs", "give_back", "exit_wakes(unlock_wakes(old), waiting)", "waiting != 0"),
    # The end of a thread calls a function that the key does not have.
    ("velc-thread", "keys.rs", "take", "value.addr() == 0 || dtor.addr() == 0 ||", "value.addr() == 0 ||"),
    ("velc-lock", "crowd.rs", "on_exit", "s.published = transfer.publication();", "s.published = None;"),
    ("velc-thread", "rwlock.rs", "enter", "word, observed, next, Ordering::Acquire", "word, observed, next, Ordering::Relaxed"),
    ("velc-thread", "rwlock.rs", "leave", "word, old, next, Ordering::Release", "word, old, next, Ordering::Relaxed"),
    ("velc-thread", "rwlock.rs", "enter", "mine = on_enter(&mut c, mine, transfer,", """assert(before.published is Some ==> transfer.read() == before.published);
                            mine = on_enter(&mut c, mine, transfer,"""),
    ("velc-thread", "rwlock.rs", "enter", "word, observed, next,", "word, next, next,"),
    ("velc-thread", "rwlock.rs", "tell", "if wake || more {", "if more {"),
    ("velc-thread", "rwlock.rs", "leave", "word, old, next,", "word, old, old,"),
    ("velc-thread", "rwlock.rs", "tell", "{ wake_crowd(at, command, Tracked(inv), Tracked(share)) }", "{ Tracked(share) }"),
    ("velc-thread", "rwlock.rs", "leave", "tell(at, command, wake, more,", "tell(at, command, false, more,"),
    ("velc-thread", "rwlock.rs", "leave", "state::command(rw.shared, true)", "129"),
    ("velc-thread", "rwlock.rs", "enter", "state::command(shared, false)", "128"),
    ("velc-thread", "rwlock.rs", "enter", "inv.constant(), before, exclusive)", "inv.constant(), before, !exclusive)"),
    # Success without the lock, and the lock with an error.
    ("velc-thread", "rwlock.rs", "enter", "return (late, Tracked(mine));", "return (0, Tracked(mine));"),
    ("velc-thread", "rwlock.rs", "enter", "return (0, Tracked(mine));", "return (16, Tracked(mine));"),
    # The thread gets the other kind of part.
    ("velc-thread", "rwlock.rs", "take", "enter(rw, writer, blocking,", "enter(rw, !writer, blocking,"),
    ("velc-thread", "rwlock.rs", "unlock", "if free { 0 } else { state::INVALID }", "if free { state::INVALID } else { 0 }"),
    ("velc-thread", "rwlock.rs", "expired", "if until.addr() == 0 {", "if until.addr() == 8 {"),
    # A part is given back twice, or by a thread that has none.
    ("velc-thread", "rwlock.rs", None, "", """fn twice(rw: &RwLock, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    requires of(rw, inv), owns(share, inv, writer()),
{
    unlock(rw, Tracked(inv), Tracked(share));
    unlock(rw, Tracked(inv), Tracked(share));
}"""),
    ("velc-thread", "rwlock.rs", None, "", """fn stranger(rw: &RwLock, Tracked(inv): Tracked<&SharedCrowd>)
    requires of(rw, inv),
{
    unlock(rw, Tracked(inv), arrive_in_crowd(Tracked(inv)));
}"""),
    ("sem", "standalone.rs", "publish", "waiters!=0 || v>=0x80000000 {0x7fffffff}", "waiters!=0 {0x7fffffff}"),
    ("sem", "standalone.rs", "post", "if n != 0 {", "if n > 1 {"),
    ("sem", "standalone.rs", "post", "wake(at, flag, n,", "wake(at, flag, 1,"),
    ("sem", "standalone.rs", "post", "v, next)", "v, v)"),
    ("sem", "standalone.rs", "try_take", "v, next)", "v, v)"),
    ("sem", "standalone.rs", "try_take", "return (false,", "return (true,"),
    ("sem", "standalone.rs", "wait_for_token", "if !retry(e)", "if e != 11"),
    ("sem", "standalone.rs", "wait_for_token", "0, marker)", "1, marker)"),
    ("sem", "standalone.rs", "wait_for_token", "if taken {", "if !taken {"),
    # The result for C, and what sem_getvalue and sem_init say.
    # The thread ends although it is counted, or could have a token.
    ("sem", "standalone.rs", "allow_cancellation", "if e == 125 {", "if e == 0 {"),
    ("sem", "standalone.rs", "wait_for_token", "        let mut e = malformed(time);\n", """        cancellation_point(Ghost(inv.constant()), Tracked(&mine));
        let mut e = malformed(time);
"""),
    # The same, but it shows the state of a thread that never came, or its own call again.
    ("sem", "standalone.rs", "wait_for_token", "        let mut e = malformed(time);\n", """        let tracked other = shared::arrive(inv.constant());
        cancellation_point(Ghost(inv.constant()), Tracked(&other));
        let mut e = malformed(time);
"""),
    ("sem", "standalone.rs", None, "", """fn stranger(Ghost(k): Ghost<Names>, Tracked(other): Tracked<Me>)
    requires other.owes(k, free()),
{
    cancellation_point(Ghost(k), Tracked(&other));
}"""),
    ("sem", "shared.rs", None, "", """proof fn twice(tracked call: Call, k: Names) {
    let tracked one = begin(call, k);
    let tracked two = begin(call, k);
}"""),
    ("sem", "standalone.rs", "malformed", "if time.addr() == 0 {", "if time.addr() == 8 {"),
    ("sem", "standalone.rs", "hold_cancellation", "if mode == 1 || mode == 2 {", "if mode != 0 {"),
    ("sem", "standalone.rs", "post_answer", "if done { 0 }", "if !done { 0 }"),
    ("sem", "standalone.rs", "try_answer", "if done { 0 }", "if !done { 0 }"),
    ("sem", "standalone.rs", "wait_answer", "if e == 0 { 0 }", "if e != 0 { 0 }"),
    ("sem", "standalone.rs", "sem_trywait", "try_answer(", "post_answer("),
    ("sem", "standalone.rs", "tokens_now", "count(v) as i32", "v as i32"),
    ("sem", "standalone.rs", "make", "fresh(value, flag)", "fresh(0, flag)"),
    ("sem", "standalone.rs", "sem_init", "make(v, flag)", "make(v, 0)"),
    # A wakeup and a sleep that do not meet, or that nobody repeats.
    ("sem", "standalone.rs", "post", "let flag = s.flag;", "let flag = 128;"),
    ("sem", "standalone.rs", "park", "s.flag)", "0)"),
    ("sem", "standalone.rs", "wake", "if e == 38 && op & 128 != 0 {", "if e == 38 && op & 128 == 0 {"),
    ("sem", "standalone.rs", "wake", "op & !128", "op"),
    # A thread sleeps whatever the value is.
    ("sem", "standalone.rs", "wait_once", "op, marker,", "op, 0,"),
    # The count of waiters.
    ("sem", "standalone.rs", "wait_for_token", "c.waiters), 1)", "c.waiters), 2)"),
    ("sem", "standalone.rs", "wait_for_token", "let Tracked(after) = leave(s, Tracked(inv), Tracked(mine));", "let Tracked(after): Tracked<Me> = Tracked(mine);"),
    ("sem", "standalone.rs", "leave", "c.waiters), 1)", "c.waiters), 2)"),
    ("sem", "standalone.rs", "park", """    let Tracked(me) = leave(s, Tracked(inv), Tracked(me));
    allow_cancellation(allowed, e, Ghost(inv.constant()), Tracked(&me));
""", """    allow_cancellation(allowed, e, Ghost(inv.constant()), Tracked(&me));
    let Tracked(me) = leave(s, Tracked(inv), Tracked(me));
"""),
    # A thread that was woken gives up, and shows a debt that is not its own.
    ("sem", "standalone.rs", "wait_for_token", """        if !retry(e) {
            return (e, Tracked(mine));""", """        if e != 11 {
            let Tracked(other) = unsafe { caller() };
            return (if e == 0 { 4 } else { e }, Tracked(begin(other, inv.constant())));"""),
    # A change that keeps every count right but is no step: a mark beside a token.
    ("sem", "standalone.rs", "wait_for_token", """0, marker);
            proof {
                if _marks is Ok {
                    on_mark(&mut c, inv.constant(), before);
                }
            }""", """1, marker | 1);
            proof {
                assert(0x80000000u32 | 1 == 0x80000001) by (bit_vector);
                assert(0x80000001u32 & 0x7fffffff == 1 && 1u32 & 0x7fffffff == 1) by (bit_vector);
                assert(sound(room(c), inv.constant().initial));
            }"""),
    ("stdio", "streams.rs", "setvbuf", "unsafe { Buffer::replace(b, start, cap) };", "Buffer::unbuffered(b);"),
    ("stdio", "streams.rs", "setvbuf", "ptr_mut_write(fp, Tracked(flags), bits | F_SVB)", "ptr_mut_write(fp, Tracked(flags), bits ^ F_SVB)"),
    ("stdio", "streams.rs", "setvbuf", "if line_mode {", "if mode == 1 {"),
    ("stdio", "stdio_ext.rs", "setlinebuf", "setvbuf(p, ptr::null_mut(), 1, 0,", "setvbuf(p, ptr::null_mut(), 0, 0,"),
    ("stdio", "streams.rs", "__fmodeflags", "Text::known(mode,", "Text::known(mode.with_addr(mode.addr() ^ 1),"),
    ("stdio", "streams.rs", "__fmodeflags", "\n    plan.flags\n}", "\n    plan.flags ^ 1\n}"),
    ("stdio", "output_bounds.rs", "build_mode", "ModePlan{access,", "ModePlan{access:access & WR,"),
    ("stdio", "output_bounds.rs", "build_mode", "0o2100i32", "0o100i32"),
    ("stdio", "buffer_math.rs", "write_step", "Some((true,first-sent,second))", "Some((true,first,second))"),
    ("stdio", "buffer_math.rs", "write_step", "second-(sent-first)", "second"),
    ("stdio", "seek_math.rs", "tell_origin", "pending!=0&&append{2}", "append{2}"),
    ("stdio", "seek_math.rs", "logical_position", "-unread as i64)", ")"),
    ("stdio", "seek_math.rs", "reopen_status", "flags & !(0o100i32 | 0o200i32 | 0o2000000i32);\n assert",
     "flags & !(0o100i32 | 0o200i32);\n assert"),
    ("stdio", "wide_streams.rs", "decoder_width", "Some(1)", "Some(code)"),
    ("stdio", "wide_streams.rs", "chunk_room", "Some(used+n)", "Some(used)"),
    ("stdio", "wide_streams.rs", "wide_line_last", "(n-1) as usize", "n as usize"),
    ("stdio", "lines_math.rs", "line_window", "room-i-1", "room-i"),
    ("stdio", "lines_math.rs", "line_admits", "room-i>1", "room-i>0"),
    ("stdio", "lines_math.rs", "delimiter_span", "(i+1,true)", "(i,true)"),
    ("stdio", "lines_math.rs", "delimiter_span", "(i+k+1,true)", "(i+k,true)"),
    ("stdio", "lines_math.rs", "equal_bytes", "\n    t\n}", "\n    t>>1\n}"),
    ("stdio", "lines_math.rs", "first_equal", "(n/8) as usize", "(n/8+1) as usize"),
    ("stdio", "output_bounds.rs", "io_count", "Some(size*count)\n    } else if", "Some(count)\n    } else if"),
    ("stdio", "output_bounds.rs", "render_digits", "raw,base,upper,emit_zero", "raw,10,upper,emit_zero"),
    ("stdio", "output_bounds.rs", "digits_in", "start==24 || v!=0", "v!=0"),
    ("stdio", "pos_printf.rs", "preflight", "let b=input.pop();", "let b=input.peek();"),
    ("stdio", "pos_printf.rs", "takes_plain", "b'n'|b'C'|b'S'", "b'n'|b'C'|b'S'|b'm'"),
    ("stdio", "pos_printf.rs", "format_kind", "b'C' if len==PLAIN=>UINT", "b'C' if len==PLAIN=>UNUSED"),
    ("stdio", "buffer_math.rs", "read_split", "Some((n,got-front))", "Some((n,got-front-1))"),
    ("stdio", "buffer_math.rs", "buffer_plan", "{size-UNGET}", "{size}"),
    ("stdio", "buffer_math.rs", "choose_orientation", "old!=0||requested==0{old}", "requested==0{old}"),
    ("stdio", "memstream.rs", "position", "target>cap as i128", "target>=cap as i128"),
    ("stdio", "memstream.rs", "available", "pos>=end{0}else if end-pos<want{end-pos}else{want} }", "pos>=end{0}else{want} }"),
    ("stdio", "memstream.rs", "storage", "end+1", "end"),
    # A format or a mode is one string: no reader leaves it, and nobody can say two
    # things about one byte of it.
    ("stdio", "output_bounds.rs", "raw_mode_flags", "let first=text.look(0);",
     "let first=text.look(0);\n    let other=text.again().look(0);\n    assert(first==7 && other==9);"),
    ("stdio", "output_bounds.rs", "raw_mode_flags", "if c==0 {", "if c==1 {"),
    ("stdio", "output_bounds.rs", "decimal_scan", "if b<b'0' || b>b'9' {", "if b>b'9' {"),
    ("stdio", "format_grammar.rs", "scan_flags", "flags|=bit;", "flags&=bit;"),
    ("stdio", "format_grammar.rs", "scan_literal", "if b==0 || b==b'%' {", "if b==b'%' {"),
    ("stdio", "format_grammar.rs", "scan_length", "(2,HH)", "(3,HH)"),
    ("stdio", "format_grammar.rs", "literal", "self.0.pass(n+2*pairs);", "self.0.pass(n+2*pairs+1);"),
    ("stdio", "format_grammar.rs", "literal", "self.0.first(n+pairs)", "self.0.first(n+2*pairs)"),
    ("stdio", "format_grammar.rs", "number", "self.0.pass(n);", "self.0.pass(n+1);"),
    ("stdio", "format_grammar.rs", "pop", "if b!=0 {self.0.skip();}", "self.0.skip();"),
    ("stdio", "format_grammar.rs", "digits", "if b<b'0' || b>b'9' {return;}", "if b>b'9' {return;}"),
    ("velc-base", "caller.rs", "look/2", "self.at.addr() + i)", "self.at.addr() + i + 1)"),
    ("velc-base", "caller.rs", "pass", "from: Ghost(self.from@ + k)", "from: Ghost(self.from@)"),
    ("velc-base", "caller.rs", "again", "at: self.at,", "at: self.at.with_addr(0),"),
    ("velc-base", "caller.rs", "length", "while i < most", "while i <= most"),
    ("velc-base", "caller.rs", "byte_len", "self.char_at(i) != 0", "self.char_at(i) == 0"),
    # A line of fgets: past the array, without a zero, not all that was read, or on
    # past a newline.
    ("stdio", "output_bounds.rs", "cached_line", "let to=at(dst,i);", "let to=dst;"),
    ("stdio", "output_bounds.rs", "cached_line", "head(window,n)", "window"),
    ("stdio", "output_bounds.rs", "cached_line", "b'\\n'", "b'\\r'"),
    ("stdio", "output_bounds.rs", "read_line", "while i<cap-1", "while i<cap"),
    ("stdio", "output_bounds.rs", "read_line", "            i+=count;\n", ""),
    ("stdio", "output_bounds.rs", "read_line", "store(at(dst,i),0,", "store(at(dst,i),1,"),
    ("stdio", "output_bounds.rs", "read_line", "if b==10 {break}", ""),
    # The bytes of a stream: past the end of a window, without a value, or not
    # the right ones.
    ("stdio", "buffer.rs", "peek", "if n == 0 { &[] } else { lent(self.c.rpos, n, Tracked(self.bytes.borrow())) }",
     "lent(self.c.rpos, n, Tracked(self.bytes.borrow()))"),
    ("stdio", "buffer.rs", "peek", "lent(self.c.rpos, n,", "lent(self.c.rpos, n + 1,"),
    ("stdio", "buffer.rs", "next", "if from.addr() == self.c.rend.addr() {", "if from.addr() > self.c.rend.addr() {"),
    ("stdio", "buffer.rs", "next", "let rpos = at(from, 1);", "let rpos = from;"),
    ("stdio", "buffer.rs", "skip", "if n < left { n } else { left }", "n"),
    ("stdio", "buffer.rs", "take", "if n < left { n } else { left }", "n"),
    ("stdio", "buffer.rs", "take", "copy(from, dst, n,", "copy(from, dst, n / 2,"),
    ("stdio", "buffer.rs", "push_one", "before(self.c.rpos, 1)", "self.c.rpos"),
    ("stdio", "buffer.rs", "push_back", "text.len() > self.c.rpos.addr() - self.c.floor.addr()", "text.len() > self.c.rpos.addr()"),
    ("stdio", "buffer.rs", "put", "if to.addr() == self.c.wend.addr() {", "if to.addr() > self.c.wend.addr() {"),
    ("stdio", "buffer.rs", "append", "n > self.c.wend.addr() - to.addr()", "n > self.c.size"),
    ("stdio", "buffer.rs", "append", "let wpos = at(to, n);", "let wpos = at(to, n - 1);"),
    # Windows that do not belong to the memory, or that are both in use.
    ("stdio", "buffer.rs", "new/2", "lend(buf, UNGET, size,", "lend(buf, 0, size,"),
    ("stdio", "buffer.rs", "replace", "lend(buf, UNGET, size,", "lend(buf, UNGET, size / 2,"),
    ("stdio", "buffer.rs", "window", "before(self.c.buf, UNGET)", "before(self.c.buf, UNGET + 1)"),
    ("stdio", "buffer.rs", "window", "rpos, rend, floor, wpos: ptr::null_mut(), wbase: ptr::null_mut(), wend: ptr::null_mut(), ..self.c",
     "rpos, rend, floor, ..self.c"),
    ("stdio", "buffer.rs", "start_writing", "at(buf, self.c.size)", "at(buf, self.c.size + 1)"),
    ("stdio", "buffer.rs", "start_writing", "rpos: ptr::null_mut(), rend: ptr::null_mut(), wpos: buf", "wpos: buf"),
    ("stdio", "buffer.rs", "start_reading", "at(self.c.buf, self.c.size)", "at(self.c.buf, 1)"),
    ("stdio", "buffer.rs", "stop_writing", "wend: ptr::null_mut(), ..self.c", "..self.c"),
    ("stdio", "buffer.rs", "hand_over", "Cursors { wpos: start, ..self.c }", "Cursors { wbase: self.c.wpos, ..self.c }"),
    # What a read leaves in the buffer, and which byte the caller gets of it.
    ("stdio", "buffer.rs", "receive", "kernel_read(fd, buf, cap,", "kernel_read(fd, buf, cap + 1,"),
    ("stdio", "buffer.rs", "receive", "kernel_readv(fd, dst, front,", "kernel_readv(fd, dst, n + 1,"),
    ("stdio", "buffer.rs", "receive", "self.window(at(buf, 1), at(buf, cached));", "self.window(at(buf, 1), at(buf, cap));"),
    ("stdio", "buffer.rs", "receive", "self.window(at(buf, 1), at(buf, cached));", "self.window(buf, at(buf, cached));"),
    ("stdio", "buffer.rs", "receive", "store(at(dst, n - 1), first,", "store(at(dst, n), first,"),
    ("stdio", "buffer.rs", "received", "got as usize <= n", "true"),
    ("stdio", "buffer.rs", "receive_from", "read.call(dst, front,", "read.call(dst, n + 1,"),
    ("stdio", "buffer.rs", "receive_from", "self.window(at(buf, 1), at(buf, got as usize));", "self.window(at(buf, 1), at(buf, cap));"),
    ("stdio", "buffer.rs", "receive_from", "if got as usize != front || front == n {", "if front == n {"),
    # Bytes that are sent twice, not at all, or from the wrong place.
    ("stdio", "buffer.rs", "send", "before(end, first), first,", "before(end, buffered), first,"),
    ("stdio", "buffer.rs", "send", "at(p as *mut u8, n - second), second,", "p as *mut u8, second,"),
    ("stdio", "buffer.rs", "send", "Err(if both { 0 } else { n - second })", "Err(if both { 0 } else { second })"),
    ("stdio", "buffer.rs", "send", "                self.stop_writing();\n", ""),
    ("stdio", "buffer.rs", "load", "if n < cap { n } else { cap }", "n"),
    ("stdio", "buffer.rs", "load", "self.window(buf, at(buf, n));", "self.window(buf, at(buf, cap));"),
    ("stdio", "buffer.rs", "add_one", "self.c.buf.with_addr(self.c.rend.addr())", "self.c.buf"),
    ("stdio", "buffer.rs", "extend", " || n > c.size - (c.rend.addr() - c.rpos.addr())", ""),
    ("stdio", "buffer.rs", "extend", "c.rpos.addr() != c.buf.addr() || ", ""),
    # The memory behind a stream.
    ("stdio", "memstream.rs", "new/1", "if len <= cap { len } else { cap }", "len"),
    ("stdio", "memstream.rs", "read", "available(self.pos, self.len, n)", "available(self.pos, usize::MAX, n)"),
    ("stdio", "memstream.rs", "load", "available(self.pos, self.len, usize::MAX)", "available(self.pos, usize::MAX, usize::MAX)"),
    ("stdio", "memstream.rs", "load", "self.pos += got;", "self.pos += n;"),
    ("stdio", "memstream.rs", "write/1", "available(self.pos, self.cap, n)", "n"),
    ("stdio", "memstream.rs", "write/1", "if self.len < self.cap {", "if self.len <= self.cap {"),
    ("stdio", "memstream.rs", "write/1", "self.end(self.cap - 1);", "self.end(self.cap);"),
    ("stdio", "memstream.rs", "reserve/1", "if cap == self.cap {", "if cap >= self.cap {"),
    ("stdio", "memstream.rs", "enlarge", "resize(*data, new * W,", "resize(*data, new,"),
    ("stdio", "memstream.rs", "advance", "self.pos <= self.cap && n <= self.cap - self.pos", "true"),
    ("stdio", "memstream.rs", "write/2", "self.pos <= self.cap && n <= self.cap - self.pos", "n <= self.cap"),
    ("stdio", "memstream.rs", "put", "self.pos >= self.cap || i >= self.cap - self.pos", "self.pos >= self.cap"),
    ("stdio", "memstream.rs", "put", "(self.pos + i) * 4", "(self.pos + i + 1) * 4"),
    ("stdio", "wide_scan.rs", "set_contains", "||c==hi", ""),
    ("stdio", "wide_scan.rs", "text_extent", "Some(n*4)", "Some(n*2)"),
    ("stdio", "wide_scan.rs", "text_low", "used>cap-4", "used>=cap-4"),
    # The array of a printf: each place once, and the zero.
    ("stdio", "sink.rs", None, "", """fn twice(Tracked(places): Tracked<&mut Places<u8>>)
    requires good(*old(places)), old(places).next == 1, old(places).size == 1,
{
    proof { let tracked more = claim::<u8>(places, 1); }
}"""),
    # The promise counts what it gave, so a right that starts again does not fit it.
    ("stdio", "sink.rs", None, "", """unsafe fn anew(Tracked(places): Tracked<&mut Places<u8>>)
    requires good(*old(places)), old(places).next == 0, old(places).size == 1,
{
    proof { let tracked first = claim::<u8>(places, 1); places.next = 0; places.size = 0; }
    unsafe { printed(&Piece::Same(&0u8, 1), Ghost(places.cells), Tracked(places)) };
}"""),
    ("stdio", "sink.rs", None, "", """fn again<'a>(array: Array<'a, u8>)
    requires array.all().len() == 1, array.most() == 1,
{
    let mut array = array;
    array.push(1, 0);
}"""),
    # A size that the C caller gave tells nothing about the places that are there.
    ("stdio", "sink.rs", None, "", """fn beyond(Tracked(places): Tracked<&mut Places<u8>>)
    requires good(*old(places)), old(places).next == 0, old(places).cap == 2, old(places).size == 1,
{
    proof { let tracked more = claim::<u8>(places, 2); }
}"""),
    ("stdio", "sink.rs", "reach", "unsafe{printed(&piece,Ghost(*cells),Tracked(places))};", ""),
    # The promise is for what is stored next, and not for more.
    ("stdio", "sink.rs", "reach", "claim::<T>(places,n)", "claim::<T>(places,n+1)"),
    ("stdio", "sink.rs", "add_one", "Piece::Same(&v,1)", "Piece::Same(&v,2)"),
    ("stdio", "sink.rs", "add_equal", "Piece::Same(&b,n)", "Piece::Same(&b,n+1)"),
    ("stdio", "sink.rs", "new/1", "requires cap==0 || pointing(at),", ""),
    ("stdio", "sink.rs", "reach", "claim::<T>(places,n)", "claim::<T>(places,n-1)"),
    ("stdio", "sink.rs", "add_one", "put(at,k,v,", "put(at,0,v,"),
    ("stdio", "sink.rs", "add_bytes", "copy(from,at,k,", "copy(from,at,0,"),
    ("stdio", "sink.rs", "add_equal", "set_bytes(at,k,b,n,", "set_bytes(at,k,b,n-1,"),
    ("stdio", "sink.rs", "others", "gone:gone+next,", "gone,"),
    ("stdio", "sink.rs", "rest", "cap:self.cap-k,", "cap:self.cap,"),
    ("stdio", "sink.rs", "rest", "self.at.addr()+k)", "self.at.addr()+k-1)"),
    ("stdio", "sink.rs", "widen", "self.push(k+i,from[i] as i32);", "self.push(k+i,from[0] as i32);"),
    ("stdio", "sink.rs", "put_bytes", "if part.len()!=0 {a.store(at,part);}", "a.store(at,s);"),
    ("stdio", "sink.rs", "put_unit", "if fits {a.push(at,c);}", "a.push(at,c);"),
    ("stdio", "sink.rs", "put_equal", "if k!=0 {a.widen_equal(at,b,k);}", ""),
    ("stdio", "sink.rs", "piece", "head(s,n)", "s"),
    ("stdio", "sink.rs", "fill", "left-=k;", "left-=k-1;"),
    ("stdio", "sink.rs", "flood", "let n=2147483647-self.len;", "let n=2147483646-self.len;"),
    ("stdio", "sink.rs", "flood", "Some((next,k))=append(self.len,n,self.target.room())", "Some((next,k))=append(self.len,n,usize::MAX)"),
    ("stdio", "sink.rs", "fill", "let Some((next,k))=append(self.len,n,self.target.room()) else {", "self.flood(b,Ghost(n as int));\n        let Some((next,k))=append(self.len,n,self.target.room()) else {"),
    ("stdio", "sink.rs", "terminate", "a.push(i,0);\n                    assert(a.all()==narrowed(", "a.push(len,0);\n                    assert(a.all()==narrowed("),
    ("stdio", "sink.rs", "admits", "append(self.len,n,0).is_none()", "append(0,n,0).is_none()"),
    ("stdio", "sink.rs", "begin", "if self.admits(n).is_ok()", "if n<=0x7fff_ffff"),
    ("stdio", "sink.rs", "begin", "if self.target.is_stream() {", "{"),
    ("stdio", "stdio.rs", "integer", "if long {Err(EOVERFLOW)} else {Ok(())}", "if long {Ok(())} else {Ok(())}"),
    # The array entries must borrow a cursor, check the format and propagate a rejected plan.
    ("stdio", "arguments.rs", "copy_from", "look(args,0,Ghost(1),cells)", "look(args,1,Ghost(1),cells)"),
    ("stdio", "stdio.rs", "vsnprintf", "cap==0 || pointing(dst),", ""),
    ("stdio", "stdio.rs", "vsnprintf", "pointing(args as *mut Args),", ""),
    ("stdio", "stdio.rs", "vsprintf", "pointing(fmt as *mut u8),", ""),
    ("stdio", "stdio.rs", "render", "set_errno(e); -1", "set_errno(e); 0"),
    ("stdio", "stdio.rs", "write", "Err(e)=>Err(e),", "Err(_)=>Ok(()),"),
    # The parts of an integer, and the sizes of a conversion.
    ("stdio", "stdio.rs", "read", "if left {flags|=LEFT;}\n            w", "given as usize"),
    ("stdio", "stdio.rs", "read", "input.pop();\n            return Ok(Self", "return Ok(Self"),
    ("stdio", "stdio.rs", "read", "prec:None,len:PLAIN,conv:c", "prec:Some(0),len:PLAIN,conv:c"),
    ("stdio", "stdio.rs", "placed", "if self.flags&LEFT!=0 {out.repeat(b' ',padding)?;}", "if self.flags&LEFT==0 {out.repeat(b' ',padding)?;}"),
    ("stdio", "stdio.rs", "sign", "if negative {&[b'-']}", "if negative {&[b'+']}"),
    ("stdio", "stdio.rs", "sign", "self.conv==b'x' && self.flags&ALT!=0", "self.conv==b'x'"),
    ("stdio", "stdio.rs", "integer", "b'o'=>8,", "b'o'=>10,"),
    ("stdio", "stdio.rs", "integer", "!precise||wanted!=0||ptr);", "true);"),
    ("stdio", "stdio.rs", "integer", "self.flags&(ZERO|LEFT)==ZERO && !precise", "self.flags&(ZERO|LEFT)==ZERO"),
    ("stdio", "stdio.rs", "integer", "base==8&&self.flags&ALT!=0", "false"),
    ("stdio", "stdio.rs", "integer", "z-inner,inner,digits", "z,inner,digits"),
    ("stdio", "stdio.rs", "field", "out.repeat(b'0',zeros+1)?;", "out.repeat(b'0',zeros)?;"),
    ("stdio", "stdio.rs", "field", "digits[0]==b'0'", "digits[0]==b'1'"),
    ("stdio", "stdio.rs", "field", "        out.bytes(prefix)?;\n        out.repeat(b'0',fill)?;", "        out.repeat(b'0',fill)?;\n        out.bytes(prefix)?;"),
    ("stdio", "stdio.rs", "given_precision", "if p<0 {None} else {Some(p as usize)},\n{if p<0 {None}", "if p<0 {None} else {Some(p as usize)},\n{if p<=0 {None}"),
    ("stdio", "stdio.rs", "word/1", "if limit<null.len() {head(null,limit)} else {null}", "null"),
    # Strings and counts of the program.
    ("stdio", "arguments.rs", "distant", "while i<position\n", "while i<=position\n"),
    ("stdio", "arguments.rs", "distant", "i+=1;", ""),
    ("stdio", "arguments.rs", "save_count", "unsafe{promised(p,Ghost(len))};", ""),
    ("stdio", "stdio.rs", "word/1", "if p.addr()!=0 {", "if limit!=0 {"),
    ("stdio", "stdio.rs", "word/1", "unsafe{text_promised(p,Ghost(limit))};", ""),
    ("stdio", "wide_print.rs", "convert", "if p.addr()==0 {null_text()} else {p}", "p"),
    ("stdio", "wide_scan.rs", "text", "unsafe{promised(dst as *const u8,Ghost(L))};", ""),
    ("stdio", "wide_scan.rs", "text", "unsafe{text_promised(dst,Ghost(1))};", ""),
    ("velc-base", "caller.rs", "limited", "most == 0 || pointing(at as *mut u8),", "most == 0 || aligned(at as *mut u8),"),
    ("stdio", "wide_scan.rs", "run", "unsafe{promised(dst as *const u8,Ghost(if dst@.addr==0 {BIG_L} else {number_length(spec.code,spec.size)}))};", ""),
    ("stdio", "wide_scan.rs", "reserve", ",vstd::layout::align_of::<T>()<=16,", ","),
    ("stdio", "wide_print.rs", "piece", "requires sp.fits(),", ""),
    # No byte is at the last address.
    ("stdio", "wide_print.rs", "narrow_string", "sp.prec==Some(0usize) || lendable(at as *mut u8,1),", "sp.prec==Some(0usize) || super::super::caller::aligned(at as *mut u8),"),
    ("stdio", "wide_print.rs", "convert", "unsafe{text_promised(p,Ghost(most))};", ""),
    # The locale is known only during the call, and a later call can have another one.
    ("stdio", "narrow_wide.rs", None, "", """fn forever()->(r:Tracked<Here<'static>>) {
    let tracked mut call=();
    unsafe{locale(Tracked(&mut call))}
}"""),
    ("stdio", "narrow_wide.rs", None, "", """fn later(wc:i32)
    requires !(0<=wc<128),
{
    let mut data=[0u8;4];
    let tracked mut call=();
    let Tracked(here)=unsafe{locale(Tracked(&mut call))};
    let a=write_char(&mut data,wc,Tracked(&here));
    let tracked mut next=();
    let Tracked(now)=unsafe{locale(Tracked(&mut next))};
    let b=write_char(&mut data,wc,Tracked(&now));
    assert(a>=0 && b>=0 ==> a==b);
}"""),
    ("stdio", "narrow_wide.rs", "string", "proof {if limit!=0 {fits_wide(s as *const u8);}}", ""),
    ("stdio", "buffer.rs", "replace", ", old(self).joins(buf, size as int),", ","),
    ("stdio", "buffer.rs", "new/2", "requires reachable(buf, UNGET as int, size as int),", ""),
    ("stdio", "arguments.rs", "save_count", "p as *mut u16,1)}", "p as *mut u16,0)}"),
    ("stdio", "arguments.rs", "save_count", "to.set(0,count as u8);", "to.set(1,count as u8);"),
    ("stdio", "narrow_wide.rs", "item", "at.addr()+i*4", "at.addr()+i"),
    ("stdio", "narrow_wide.rs", "item", "at.addr()+i*4", "at.addr()+i*4+4"),
    ("stdio", "narrow_wide.rs", "letter", "requires s.whole(),s.there(i),", "requires s.whole(),"),
    ("stdio", "stdio.rs", "address", "    p.addr() as u64\n", "    0\n"),
    ("stdio", "narrow_wide.rs", "string", "while can_read(bytes,limit)", "while can_read(bytes,limit.saturating_add(1))"),
    ("stdio", "narrow_wide.rs", "string", "if c==0 {break;}", ""),
    ("stdio", "narrow_wide.rs", "string", "Projection::Stop=>break,", "Projection::Stop=>{count+=1;continue;}"),
    ("stdio", "narrow_wide.rs", "encoded", "return Ok(([b,0,0,0],1));", "return Ok(([b,0,0,0],2));"),
    ("stdio", "pos_printf.rs", "position", "    Ok(Some(i))\n", "    Ok(Some(i-1))\n"),
    ("stdio", "pos_printf.rs", "position", "if !single {return Err(EINVAL);}\n    let Some(i)=digit_pos(first) else {return Err(EINVAL);};",
     "let i=(first-b'0') as usize;"),
    ("stdio", "pos_printf.rs", "replaces_overflow", "{flags&ALT!=0 && conv==b'o'}", "{conv==b'o'}"),
    ("stdio", "pos_printf.rs", "mark", "self.top=high;", "self.top=high+1;"),
    ("stdio", "pos_printf.rs", "values", "while i<=MAX_POSITION\n", "while i<=MAX_POSITION+1\n"),
    ("stdio", "pos_printf.rs", "selected", "if i<=MAX_POSITION {Ok(values[i])} else {Err(EINVAL)}", "Ok(values[i])"),
    ("stdio", "pos_printf.rs", "render", "if kind==0 && sp.conv!=b'n' && !super::is_float(sp.conv) && !width_fits(width,len) {return Err(EOVERFLOW);}", "let sp=Spec{width:width+1,..sp};"),
    ("stdio", "pos_printf.rs", "plan", "        let b=input.pop();\n        if b==0 {break;}", "        let b=input.pop();\n        if b==0 {continue;}"),
    # The array of strfmon, piece by piece.
    ("stdio", "monetary.rs", "fill", "array=array.rest(1);", ""),
    ("stdio", "monetary.rs", "fill", "if array.cap()==0 {break;}", ""),
    ("stdio", "monetary.rs", "fill", "printed.is_err() || len>=cap", "printed.is_err()"),
    ("stdio", "monetary.rs", "fill", "all.push(if len<cap {len} else {cap-1},0);", "all.push(cap-1,0);"),
    ("stdio", "monetary.rs", "flags", "_=>return Ok(left),", "_=>{}"),
    ("stdio", "monetary.rs", "directive", "Some(x)=>Ok(x)", "Some(x)=>Ok((x.0,-1))"),
    # The wide formats, and the strings that they print.
    ("stdio", "wide_print.rs", None, "", """fn beyond(at: *const u8, Tracked(s): Tracked<&mut Letters<'_>>)
    requires old(s).is(at, 1, 0, 0),
{
    let first = byte(at, 0, Tracked(s));
    let second = byte(at, 1, Tracked(s));
}"""),
    ("stdio", "wide_print.rs", None, "", """fn behind(at: *const u8, Tracked(s): Tracked<&mut Letters<'_>>)
    requires old(s).is(at, 9, 0, 0), old(s).state() is None,
{
    let first = byte(at, 0, Tracked(s));
    if single(first, Tracked(s)) { let second = byte(at, 1, Tracked(s)); }
}"""),
    ("stdio", "wide_print.rs", "advance", "if c!=0 {self.0.skip();}", "self.0.skip();"),
    ("stdio", "wide_print.rs", "digit_run", "            self.advance();\n", ""),
    ("stdio", "wide_print.rs", "argument_index", "c<b'0' || c>b'9' || ", ""),
    ("stdio", "wide_print.rs", "wchar", "out.unit(c)", "out.unit(c&127)"),
    ("stdio", "wide_print.rs", "byte", "at.addr()+i)", "at.addr()+i+1)"),
    ("stdio", "wide_print.rs", "narrow_char", "if first==0 {return Ok(None);}", ""),
    ("stdio", "wide_print.rs", "narrow_char", "Some((first as i32,i+1))", "Some((first as i32,i))"),
    ("stdio", "wide_print.rs", "long_char", "if b==0 {return Err(EILSEQ);}", ""),
    ("stdio", "wide_print.rs", "long_char", "k!=usize::MAX-1 || p-i==3", "p-i==3"),
    ("stdio", "wide_print.rs", "long_char", "let mut state=[0u32;2];", "let mut state=[1u32;2];"),
    ("stdio", "wide_print.rs", "narrow_string", "while chars<lim\n", "while chars<=lim\n"),
    ("stdio", "wide_print.rs", "narrow_string", "if open && sp.prec.is_none() && byte", "if open && byte"),
    ("stdio", "wide_print.rs", "wide_string", "if s.item(n)==0 {break;}", ""),
    ("stdio", "wide_print.rs", "wide_string", "if sp.prec.is_none() && n==lim", "if n==lim"),
    ("stdio", "wide_print.rs", "wide_format", "if debit>len {return Err(EINVAL);}", ""),
    ("stdio", "wide_print.rs", "to_array", "Some(count)", "Some(count+1)"),
    ("stdio", "wide_positional.rs", "add", "if self.high<i+1 {self.high=i+1;}", "self.high=self.high+1;"),
    ("stdio", "wide_positional.rs", "complete", "self.kinds,i).code()==0 {return false;}", "self.kinds,i).code()==1 {return false;}"),
    ("stdio", "wide_positional.rs", "complete", "while i<self.high\n", "while i+1<self.high\n"),
    ("stdio", "wide_positional.rs", "new", "while i<plan.high\n", "while i<=plan.high\n"),
    # Lines and blocks: a block that realloc took away, and the size of the new one.
    ("stdio", "reads.rs", None, "", """fn stale(p: *mut u8, Tracked(owner): Tracked<&mut Block>, Tracked(bytes): Tracked<&mut Bytes>)
    requires old(owner).at() == p, old(bytes).holds(p, p@.addr as int, p@.addr + 1), p@.addr != 0,
{
    let q = resize(p, Ghost(1), 2, Tracked(owner), Tracked(bytes));
    store(p, 0, Tracked(bytes));
}"""),
    # A right to a byte of a block that realloc or free took would be there twice when
    # the allocator gives the same address again.
    ("stdio", "reads.rs", None, "", """unsafe fn kept_over_resize(p: *mut u8, room: usize)
    requires p@.addr != 0, 0 < room, p@.addr + room <= usize::MAX,
{
    let Tracked(mut owner) = unsafe { block(p, Ghost(room as int)) };
    let Tracked(mut old) = unsafe { wanted(p, room) };
    let tracked mut none = Bytes { at: Map::tracked_empty() };
    let q = resize(p, Ghost(0), room, Tracked(&mut owner), Tracked(&mut none));
    if q.addr() == p.addr() {
        proof {
            let a = p@.addr as int;
            assert(old.at.dom().contains(a) && none.at.dom().contains(a));
            let tracked mut one = old.at.tracked_remove(a);
            super::caller::layouts();
            one.is_disjoint(none.at.tracked_borrow(a));
            assert(false);
        }
    }
}"""),
    ("stdio", "wide_scan.rs", None, "", """fn kept_over_enlarge() {
    broadcast use vstd::layout::layout_of_primitives;
    proof {units();}
    let (mut at,mut cap)=(null_mut::<u8>(),0usize);
    let tracked mut own:Option<Own<u8>>=None;
    if !enlarge(&mut at,&mut cap,2,2,Tracked(&mut own)) {return;}
    let old=at;
    let tracked mut kept;
    proof {
        assert(own->0.cells.map.dom().contains(1));
        let tracked mut o=own.tracked_take();
        kept=o.cells.map.tracked_remove(1);
        own=Some(o);
    }
    let mut less=1usize;
    if !enlarge(&mut at,&mut less,2,2,Tracked(&mut own)) {return;}
    if at.addr()==old.addr() {
        proof {
            assert(own->0.cells.map.dom().contains(1));
            kept.is_disjoint(own.tracked_borrow().cells.map.tracked_borrow(1));
            assert(false);
        }
    }
}"""),
    ("stdio", "wide_scan.rs", None, "", """fn kept_over_free() {
    broadcast use vstd::layout::layout_of_primitives;
    proof {units();}
    let (mut at,mut cap)=(null_mut::<u8>(),0usize);
    let tracked mut own:Option<Own<u8>>=None;
    if !enlarge(&mut at,&mut cap,2,2,Tracked(&mut own)) {return;}
    let old=at;
    let tracked mut kept;
    proof {
        assert(own->0.cells.map.dom().contains(1));
        let tracked mut o=own.tracked_take();
        kept=o.cells.map.tracked_remove(1);
        own=Some(o);
    }
    let mut less=1usize;
    give_back(at,&mut less,Tracked(&mut own));
    let (mut at,mut cap)=(null_mut::<u8>(),0usize);
    if !enlarge(&mut at,&mut cap,2,2,Tracked(&mut own)) {return;}
    if at.addr()==old.addr() {
        proof {
            assert(own->0.cells.map.dom().contains(1));
            kept.is_disjoint(own.tracked_borrow().cells.map.tracked_borrow(1));
            assert(false);
        }
    }
}"""),
    # A long double is stored where it fits and at a multiple of 16 only.
    ("stdio", "wide_scan.rs", None, "", """fn long_double_at_one(f:&Input) {
    let spec=Spec{position:None,discard:false,width:0,allocate:false,size:5,code:b'f'};
    let mut count=0;
    let dst=null_mut::<u8>().with_addr(1);
    unsafe{promised(dst as *const u8,Ghost(BIG_L))};
    let _=unsafe{f.number(&spec,dst,&mut count)};
}"""),
    ("stdio", "reads.rs", "scan_view", "content(*cells, n + 1)", "content(*cells, n)"),
    ("stdio", "reads.rs", "string_length", "(p, usize::MAX, Tracked(&cells.map)", "(p, 0, Tracked(&cells.map)"),
    ("core", EXTENT, "read", "self.shows_read(p, view)", "self.shows_read(p, view.take(0))"),
    ("core", STRING + "lib.rs", "shared_byte_caller", "let q = crate::extent::read_element(p, 1,", "let q = crate::extent::read_element(p, 2,"),
    ("core", STRING + "wide.rs", "shared_word_caller", "let q = crate::extent::read_element(p, 1,", "let q = crate::extent::read_element(p, 2,"),
    ("stdio", "reads.rs", "put_buffered", "c as i32 != line_byte && self.buffer().put(c)", "c as i32 == line_byte && self.buffer().put(c)"),
    ("stdio", "reads.rs", "byte_result", "if taken == 1 { c as i32 }", "if taken != 0 { c as i32 }"),
    ("stdio", "reads.rs", "send_byte", "given(p, 1)", "given(p, 0)"),
    ("stdio", "reads.rs", "put_with", "            c as i32\n        } else {", "            0\n        } else {"),
    ("stdio", "reads.rs", "put_line", "{ -1 } else { 0 }", "{ -1 } else { 1 }"),
    ("stdio", "streams.rs", "write_count", "io_count(size, count)", "io_count(size, size)"),
    ("stdio", "streams.rs", "__velc_raw_fwrite", "else { return 0; }", "else { return count; }"),
    ("stdio", "streams.rs", "__velc_raw_fwrite", "p, n, size, count", "p, n, count, size"),
    ("stdio", "streams.rs", "__velc_raw_fputc", ".put_with(c as u8, Tracked(call))", ".put_with(0, Tracked(call))"),
    ("stdio", "streams.rs", "__velc_raw_fputs", ".put_string(s)", ".put_string(core::ptr::null())"),
    ("stdio", "streams.rs", "__velc_raw_putc", "__velc_raw_fputc(c, stream, Tracked(call))", "__velc_raw_fputc(0, stream, Tracked(call))"),
    ("stdio", "streams.rs", "__overflow", "}, c as u8, Tracked(&mut call))", "}, 0, Tracked(&mut call))"),
    ("stdio", "reads.rs", "flush_pending", "self.buffer().writing()\n    }", "true\n    }"),
    ("stdio", "streams.rs", "items", "partial(done, size)", "partial(done, count)"),
    ("stdio", "reads.rs", "output_any", "let left = n - lines;", "let left = n;"),
    ("stdio", "reads.rs", "output_any", "return self.send(p, n, Tracked(bytes), Tracked(&mut call));", "return self.send(p, n + 1, Tracked(bytes), Tracked(&mut call));"),
    ("stdio", "reads.rs", "output_any", "if n != 0 && self.by_lines()", "if self.by_lines()"),
    ("stdio", "reads.rs", "text", "given(p, s.len())", "given(p, s.len() + 1)"),
    ("stdio", "reads.rs", "enlarge", "(grown, size)\n}", "(grown, wanted)\n}"),
    ("stdio", "reads.rs", "add_buffered", "buffer.take(to, room - i,", "buffer.take(to, room,"),
    ("stdio", "reads.rs", "add_buffered", "room = size;", "room = wanted;"),
    ("stdio", "reads.rs", "add_buffered", "buffer.take(at(p, i), k,", "buffer.take(p, k,"),
    ("stdio", "reads.rs", "add_buffered", "to.set(0, room);", "to.set(1, room);"),
    ("stdio", "reads.rs", "read_delimited", "if again && n == 0 { return (f.refuse(EINVAL), Ghost(p), Tracked(bytes)); }", ""),
    ("stdio", "reads.rs", "read_delimited", "if !line_admits(i, room) {", "if i >= room {"),
    ("stdio", "reads.rs", "read_delimited", "if i == 0 || !eof {", "if !eof {"),
    ("stdio", "reads.rs", "read_delimited", "Ghost(room as int), i, 0,", "Ghost(room as int), i - 1, 0,"),
    ("stdio", "reads.rs", "read_block", "n - used, Tracked(", "n, Tracked("),
    ("stdio", "reads.rs", "read_block", "if got == 0 { break; }", ""),
    # A byte goes back only where one was read, and nothing may be unread before a read.
    ("stdio", "reads.rs", "read_delimited", "f.unread(c as u8);", "f.unread(c as u8); f.unread(c as u8);"),
    ("stdio", "reads.rs", "read_delimited", "let (c, eof) = f.next();", "let (c, eof) = (0i32, false);"),
    ("stdio", "reads.rs", "next_with", "match self.buffer().next() {", "match None::<u8> {"),
    ("stdio", "reads.rs", "unread", "self.buffer().push_back(&text);", ""),
    ("stdio", "reads.rs", "unread", "let text = [c];", "let text = [c, c];"),
    # The storage of an item of a wide scanf.
    ("stdio", "wide_scan.rs", None, "", """fn gone(s: Stock<u8>)
    requires s.cap > 0,
{
    let mut s = s;
    let at = s.publish();
    s.write(0, &[0]);
}"""),
    ("stdio", "wide_scan.rs", "text_growth", "2*cap+1>=need {2*cap+1}", "2*cap+1>=need {2*cap}"),
    ("stdio", "wide_scan.rs", "text_growth", "else {need}", "else {cap}"),
    ("stdio", "wide_scan.rs", "text_extent", "if n>max/4 {None}", "if n>max {None}"),
    ("stdio", "wide_scan.rs", "reserve", "size_of::<T>()==4)", "false)"),
    ("stdio", "wide_scan.rs", "push", "s.reserve(k+n)?;", ""),
    ("stdio", "wide_scan.rs", "push", "if k+1==s.cap {s.reserve(k+2)?;}", ""),
    ("stdio", "wide_scan.rs", "push", "a.store(k,", "a.store(k+1,"),
    ("stdio", "wide_scan.rs", "end", "s.reserve(used+1)?;", ""),
    ("stdio", "wide_scan.rs", "parse/1", "            f.advance();\n        }\n        let allocate", "        }\n        let allocate"),
    ("stdio", "wide_scan.rs", "parse/2", "if c==0 {return None;}", ""),
    ("stdio", "wide_scan.rs", "contains", " && f.peek()!=0", ""),
    ("stdio", "wide_scan.rs", "text", "let room=text_room(single,limit);", "let room=limit;"),
    ("stdio", "wide_scan.rs", "text", "slot.set(0,at);", "slot.set(1,at);"),
    ("stdio", "wide_scan.rs", "run", "if ch==0 {return Ok(());}", ""),
    ("stdio", "wide_streams.rs", "read_wide_line", "requires n>0,lendable(dst,n as int),", "requires n>0,"),
    ("stdio", "wide_streams.rs", "read_wide_line", "while used<last\n", "while used<=last\n"),
    ("stdio", "wide_streams.rs", "read_wide_line", "line.set(used,0);", "line.set(used+1,0);"),
    ("stdio", "wide_streams.rs", "encode_piece", "src.skip();", ""),
    ("stdio", "wide_streams.rs", "encode_piece", "if wc==0 {return Some((used,true));}", ""),
    ("stdio", "wide_streams.rs", "write_wide", "if n==0 {return 0;}", ""),
    ("stdio", "wide_streams.rs", "add", " || text.len()>1024-self.used", ""),
    ("stdio", "wide_streams.rs", "widen_line_ascii", "if b>=128 {return (i,false);}", ""),
    ("stdio", "wide_streams.rs", "widen_line_ascii", "if b==10 {return (i,true);}", ""),
    ("stdio", "wide_streams.rs", "next_oriented", "if window.len()<4 {window.len()} else {4}", "window.len()"),
    ("stdio", "wide_streams.rs", "next_oriented", "if window.len()<4 {window.len()} else {4}", "4"),
    ("stdio", "wide_streams.rs", "next_oriented", "if n!=0 {", "{"),
    ("stdio", "wide_streams.rs", "next_oriented", "f.unread(c as u8);", "f.unread(c as u8);f.unread(c as u8);"),
    ("stdio", "wide_streams.rs", "next_oriented", "if c<0 {", "if c<-1 {"),
    ("stdio", "compat_cvt.rs", "give", "text.len()+1)}", "text.len())}"),
    ("stdio", "compat_cvt.rs", "report", "to.set(0,point);", "to.set(1,point);"),
    ("strtod", "scaled.rs", "increment", "\n    if mode==0 {above || tie && odd}", "\n    if mode==0 {above || tie}"),
    ("strtod", "limbs.rs", "divide_step", "(limb/power+carry,", "(limb/power,"),
    ("strtod", "limbs.rs", "double_step", "+carry as u64;", ";"),
    ("strtod", "limbs.rs", "double_step", "if v>1000000000{", "if v>1000000001{"),
    ("strtod", "limbs.rs", "halve_step", "(1u32<<s)-1", "(1u32<<s)-2"),
    ("strtod", "limbs.rs", "rest", "core::cmp::Ordering::Equal => if last {2}else{3},", "core::cmp::Ordering::Equal => 2,"),
    ("strtod", "limbs.rs", "double_step", "if v>1000000000", "if v>=1000000000"),
    ("intparse", "scanner.rs", "digit_in", "as u64 + 10", "as u64"),
    ("intparse", "scanner.rs", "digit_in", "base <= 10 || d < 10", "d < 100"),
    ("intparse", "scanner.rs", "leading", "v = v * base + d;", "v = v * base;"),
    ("intparse", "scanner.rs", "leading", "return (i,v,true)", "return (i,v,false)"),
    ("intparse", "scanner.rs", "observe", "s.addr() + i * size_of::<CodeUnit>()", "s.addr() + i * size_of::<CodeUnit>() + 1"),
    ("intparse", "scanner.rs", "observe", "    requires i < view.len(), units", "    requires i <= view.len(), units"),
    ("intparse", "standalone.rs", "store_end", "ptr_mut_write(end,", "ptr_mut_write(end.with_addr(end.addr() ^ 1),"),
    ("wintparse", "standalone.rs", "characters", "Seq::new((k-i+1) as nat", "Seq::new((k-i) as nat"),
    ("wintparse", "standalone.rs", "characters", "characters(view,i,k+1)", "characters(view,i+1,k+1)"),
    ("wintparse", "standalone.rs", "associate_projected", "s.addr()+i*size_of::<CodeUnit>()", "s.addr()+i"),
    ("wintparse", "standalone.rs", "store_end", "Room::new(d,1)", "Room::new(d,2)"),
    ("velc-thread", "jump.rs", "mask_address", "wrapping_add(offset)\n}", "wrapping_sub(offset)\n}"),
    ("velc-math", "invhyper.rs", "acosh_route", "else if h<c && (!f || !neg) {1}", "else if h<c {1}"),
    ("velc-math", "hyper.rs", "tanh_route", "else if h>c {3}", "else if h>c {4}"),
    ("velc-math", "atan.rs", "classify_atan", "else if mag>=0x4410000000000000{6}", "else if mag>=0x4410000000000000{5}"),
    ("velc-math", "atan32.rs", "quadrant", "else if sx && b+0x0d000000 < a {6}", "else if !sx && b+0x0d000000 < a {6}"),
    ("velc-math", "csqrt.rs", "sign32", "let r=(a&0x7fff_ffff)|(b&0x8000_0000);", "let r=(a&0x7fff_ffff)|(a&0x8000_0000);"),
    ("velc-math", "complex.rs", "project80", "{1|(ye&0x8000)}else{0}", "{1}else{0}"),
    ("velc-os", "rng.rs", "advance", "x.wrapping_add(1)", "if s == 0 {0} else {x.wrapping_add(1)}"),
    ("velc-os", "rng.rs", "advance48", "+ c as u128) %", "+ 0u128) %"),
    ("velc-os", "rng.rs", "ieee48", "+ x * 16", "+ x * 8"),
    ("velc-os", "rng.rs", "seed_words48", "low as u64 * 0x10000 + 0x330e", "low as u64 * 0x10000 + 0x330f"),
    ("velc-math", "trig.rs", "quadrant", "else {j>=2})", "else {j>2})"),
    ("velc-math", "trig32.rs", "grow", "if z<=4 {Some(z+k)}", "if z<=3 {Some(z+k)}"),
    ("velc-math", "fma64.rs", "jam", "let r=q|sticky;", "let r=q;"),
    ("velc-math", "fmaf.rs", "tweak", "let r=if inc {bits+1}else{bits-1};", "let r=if inc {bits-1}else{bits+1};"),
    ("velc-math", "log.rs", "domain", "else if i>0x7ff0000000000000u64 {3}", "else if i>0x7ff0000000000000u64 {0}"),
    ("velc-math", "pow.rs", "parity", "if e<1023 {return 0;}", "if e<1023 {return 1;}"),
    ("velc-math", "sqrt.rs", "unchanged64", "bits << 1 == 0 || bits == 0x7ff0000000000000", "bits << 1 == 0 || bits == 0xfff0000000000000"),
    ("velc-math", "fmod.rs", "compute64", "if a<b {return (x,0);}", "if a<b {return (0,0);}"),
    ("velc-math", "fmod.rs", "compute32", "if a<b {return (x,0);}", "if a<b {return (0,0);}"),
    ("velc-math", "remquo.rs", "qsign", "let b=a&0x7fffffff;", "let b=a&0x3fffffff;"),
    ("velc-math", "scalb.rs", "route", "if xx>inf||ff>inf {0}", "if xx>inf||ff>inf {1}"),
    ("velc-math", "scalb.rs", "limit", "if f&s!=0 {-65000}", "if f&s!=0 {65000}"),
    ("velc-math", "significand.rs", "residence_exp", "if e==i32::MIN {e}", "if e==i32::MIN {0}"),
    # Another split of the same power: the sum of the steps and every bound still hold.
    ("velc-bytes", "scale.rs", "plan", "Plan{stage:(2*bias)as u32,final_word:(n+bias)as u32,repeat:times}",
     "if times==1&&n<bias{Plan{stage:(2*bias-1)as u32,final_word:(n+bias+1)as u32,repeat:times}}"
     "else{Plan{stage:(2*bias)as u32,final_word:(n+bias)as u32,repeat:times}}"),
    # The same below the least power, where no clause but the one of the stage speaks of it.
    ("velc-bytes", "scale.rs", "plan", "Plan{stage:(headroom+1)as u32,final_word:(n+bias)as u32,repeat:times}",
     "if left<first+chunk{Plan{stage:headroom as u32,final_word:(n+bias+2)as u32,repeat:times}}"
     "else{Plan{stage:(headroom+1)as u32,final_word:(n+bias)as u32,repeat:times}}"),
    ("scan", "lib.rs", "decimal", "self.value * 10 + d;", "self.value * 10;"),
    ("scan", "item.rs", "decimal_field", "sum.decimal(b as u64 - 48)", "sum.decimal(57 - b as u64)"),
    ("scan", "lib.rs", "leading_decimal", "if long { 3 } else { 2 }", "2"),
    ("scan", "item.rs", "decimal_field", "self.source.consume(i);", "self.source.consume(i - 1);"),
    ("scan", "item.rs", "decimal_field", "width <= bound - i", "width <= bound"),
    ("scan", "lib.rs", "byte", "at(self.bytes, self.used + i)", "at(self.bytes, i)"),
    ("scan", "lib.rs", "consume", "self.used += n;", "self.used = n;"),
    ("scan", "lib.rs", "advance", "if self.used >= self.bytes.len()", "if self.used > self.bytes.len()"),
    ("scan", "lib.rs", "retreat", "self.used -= 1;", "self.used -= 0;"),
    ("scan", "lib.rs", "read", "self.used == self.bytes.len()", "self.used <= self.bytes.len()"),
    ("stdio", "reads.rs", "scan_refill", "self.buffer().skip(used);", "self.buffer().skip(0);"),
    ("scan", "lib.rs", "admits", "count<width}", "count<=width}"),
    ("scan", "lib.rs", "width_digit", "x as usize}", "(x+1) as usize}"),
    ("scan", "lib.rs", "modifier", "(Size::Byte,2)", "(Size::Byte,1)"),
    ("scan", "lib.rs", "signed", "u64::MAX-self.value+1", "u64::MAX-self.value"),
    ("scan", "lib.rs", "fail", "input&&count==0 {-1}", "input {-1}"),
    ("scan", "lib.rs", "decode_outcome", "code==usize::MAX-1{1}", "code==usize::MAX-2{1}"),
    ("scan", "lib.rs", "alloc_extend", "Some(2*cap+1)", "Some(2*cap)"),
    ("scan", "lib.rs", "alloc_extent", "Some(n*4)", "Some(n*2)"),
    ("scan", "text.rs", "name", "self.put(high,on);", ""),
    ("scan", "text.rs", "parse", "self.inside=[invert;256];", "self.inside=[false;256];"),
    ("scan", "real.rs", "keep_digit", "used<cap{Some", "used<=cap{Some"),
    ("scan", "real.rs", "scale", "exponent as i128+shift*unit", "exponent as i128+shift"),
    ("scan", "real.rs", "scale_text", "48+(v%10) as u8", "48+(a%10) as u8"),
    ("scan", "lib.rs", "at", "if k<s.len() {s[k]}", "if k<=s.len() {s[k]}"),
    ("scan", "lib.rs", "store", "Room::new(d as *mut u16,1)};\n            to.set(0,", "Room::new(d as *mut u16,1)};\n            to.set(1,"),
    ("scan", "lib.rs", "write_fp", "Size::Extended=>unsafe", "Size::Byte=>unsafe"),
    ("scan", "lib.rs", "number", "    requires fits(dest,if code==112{Size::Long}else{size})\n", "    requires fits(dest,size)\n"),
    ("scan", "lib.rs", "converted", "if code==112 {Size::Long} else {size}", "size"),
    ("scan", "lib.rs", "directive", "if long { *p += 1; }", "if long { *p += 0; }"),
    ("scan", "lib.rs", "directive", "at(f,*p+1)==36", "at(f,*p)!=36"),
    ("scan", "lib.rs", "directive", "if *p<f.len() {at(f,*p+1)} else {0}", "107"),
    ("scan", "lib.rs", "scan", "p=end+1;", "p=end+2;"),
    ("scan", "lib.rs", "scan", "*matches=matches.wrapping_add(1);", "*matches=matches.wrapping_add(2);"),
    ("scan", "lib.rs", "scan", "if got!=b as i32 {", "if p>=2 { *matches=1; } if got!=b as i32 {"),
    # An ordinary character of the format is read for ever.
    ("scan", "lib.rs", "scan", "        p+=1;\n        if b!=37", "        if b!=37"),
    ("scan", "lib.rs", "scan", "if p<f.len() {p+=1;}", "p+=1;"),
    ("scan", "text.rs", "write", "        self.used=k+1;", "        self.used=k+2;"),
    ("scan", "text.rs", "push", "if self.used==self.cap {", "if self.used>self.cap {"),
    ("scan", "text.rs", "push", "if self.at.addr()==0 {return Ok(());}", ""),
    ("scan", "text.rs", "field", "store.at.addr()!=0", "true"),
    ("scan", "text.rs", "field", "if allocate {null_mut()} else {dest}", "dest"),
    ("scan", "text.rs", "field", "    requires if allocate {lendable(dest as *mut *mut u8,1)} else {receives(dest,unit(wide))}\n",
     "    requires allocate ==> lendable(dest as *mut *mut u8,1)\n"),
    ("scan", "lib.rs", "scan", "unsafe {promised(dest,Ghost(Size::Long))};", ""),
    ("scan", "lib.rs", "scan", "unsafe {promised(dest,Ghost(if size is Long {Size::Int} else {Size::Byte}))};", ""),
    ("scan", "lib.rs", "scan", "if size is Long {Size::Int} else {Size::Byte}", "Size::Byte"),
    # An array at the last address, and one of wide characters at an odd address.
    ("scan", "text.rs", None, "", """fn last(at:*mut u8)
    requires at@.addr==usize::MAX,
{
    let _=unsafe {array(at,Ghost(1))};
}"""),
    ("scan", "text.rs", None, "", """fn odd(at:*mut u8)
    requires at@.addr==5,enough(at,4),
{
    let _=unsafe {array(at,Ghost(4))};
}"""),
    # A conversion of the digits of nothing, and a first digit that may be zero.
    ("scan", "real.rs", None, "", """fn nothing()->FloatValue {
    let mut ring=Ring{x:[0;LIMBS],limbs:0,part:0};
    proof {reveal_with_fuel(ten,1);}
    joined(&mut ring,0,false)
}"""),
    ("scan", "real.rs", "lex", "    let mut dot=b==46;", "    b=48;\n    let mut dot=b==46;"),
    ("scan", "real.rs", "zeros", "*b as u8==48", "*b as u8==49"),
    ("scan", "real.rs", "long", "let mut i=text.len-kept;", "let mut i=text.len;"),
    ("scan", "real.rs", "push/2", "self.x[k]*10+d", "self.x[k]*10"),
    ("scan", "real.rs", "push/2", "self.x[LIMBS-4]=last|1;", "self.x[LIMBS-4]=0;"),
    # Places of two sizes in one array of the caller, which overlap.
    ("scan", "text.rs", None, "", """fn mixed(at:*mut u8,Tracked(a):Tracked<&mut Array>)
    requires at@.addr!=0,old(a).at()==at,old(a).unit()==4,old(a).next()==0
{
    broadcast use vstd::layout::layout_of_primitives;
    let mut used:usize=0;
    let Tracked(_wide)=claim::<i32>(at,&mut used,Tracked(a));
    let Tracked(_narrow)=claim::<u8>(at,&mut used,Tracked(a));
}"""),
    ("scan", "text.rs", "write", "if self.wide {", "if !self.wide {"),
    ("scan", "text.rs", "field", "Ghost(unit(wide))", "Ghost(1)"),
    ("scan", "lib.rs", "numbered", "            i+=1;\n", ""),
    ("scan", "text.rs", "publish", "        self.done=Ghost(true);\n", ""),
    ("scan", "text.rs", "resize", "enlarge(&mut self.at,&mut self.cap,n,bytes,", "enlarge(&mut self.at,&mut self.cap,n+1,bytes,"),
    ("scan", "real.rs", "push/1", "requires old(self).wf(),old(self).len<DIGITS+EXTRA", "requires old(self).wf()"),
    ("scan", "real.rs", "push/2", "if self.limbs<LIMBS-3 {", "if self.limbs<LIMBS-2 {"),
    ("scan", "real.rs", "push/2", "if self.part==9 {", "if self.part==10 {"),
    ("scan", "real.rs", "long", "let mut i=text.len-kept;", "let mut i=text.len-kept-1;"),
    ("scan", "real.rs", "lex", "keep_digit(kept,DIGITS)", "keep_digit(kept,DIGITS+4)"),
    ("scan", "real.rs", "lex", "while i<7&&digits[i]==48", "while digits[i]==48"),
    ("scan", "real.rs", "spell", "if n<len {*b=c.get();}", "if n<=len {*b=c.get();n+=1;}"),
    # The path of glob keeps its zero, and the pattern is read up to its end.
    # The path without room for the zero, a cut that stays, a frame that keeps its
    # old neighbour, is lost or freed twice, and a length of another frame.
    ("ftw", "path.rs", "new", "        r.end(text.len());\n", ""),
    ("ftw", "path.rs", "append", "self.end(sep + 1 + name.len());", ""),
    ("ftw", "path.rs", "append", "self.end(sep + 1 + name.len());", "self.end(sep + 2 + name.len());"),
    ("ftw", "path.rs", "append", "copy_at(sep + 1, name)", "copy_at(sep + 3, name)"),
    ("ftw", "path.rs", "mend", "*at_mut(&mut self.bytes, i) = c;", ""),
    ("ftw", "path.rs", "root_base", "while i > 0 && *at(b, i - 1) != 47", "while *at(b, i - 1) != 47"),
    ("ftw", "path.rs", "is_dot", "b.len() == 2 && b[0] == 46", "b[0] == 46"),
    ("ftw", "chain.rs", "push", "up: self.top,", "up: p,"),
    ("ftw", "chain.rs", "push", "        if p.addr() == 0 {\n            return false;\n        }\n", ""),
    ("ftw", "chain.rs", "pop", "self.top = frame.up;", ""),
    ("ftw", "chain.rs", "pop", "unsafe { heap::release(p, ", "unsafe { heap::release(frame.up, "),
    ("ftw", "chain.rs", "pop", "if self.empty() { None } else { Some(self.place().len) }", "Some(self.place().len)"),
    ("ftw", "chain.rs", "pop", "            d.close();\n", "            d.close();\n            d.close();\n"),
    ("ftw", "chain.rs", "seen", "            p = f.up;\n", ""),
    ("ftw", "chain.rs", "single", ".up.addr() == 0", ".up.addr() != 0"),
    ("ftw", "standalone.rs", "layout", "child>=4096-len{None}", "child>4096-len{None}"),
    ("ftw", "standalone.rs", "enter_parent", "    path.mend(at, c, Ghost(before));\n", ""),
    ("ftw", "standalone.rs", "next", "path.append(sep, name);", "path.append(len, name);"),
    ("ftw", "standalone.rs", "next", "return Ok(Some((base, end)));", "return Ok(Some((base, end + 1)));"),
    ("ftw", "standalone.rs", "leave", "        path.end(len);\n", ""),
    ("ftw", "standalone.rs", "call", "place.base as i32, place.level", "place.len as i32 + 1, place.level"),
    ("ftw", "standalone.rs", "arrive", "let cycle = chain.seen(m.dev, m.ino);", "let cycle = chain.seen(m.dev, m.ino);\n    leave(path, chain);"),
    ("ftw", "standalone.rs", "iterate", "chain.push(Place { len, base,", "chain.push(Place { len: base, base: len,"),
    ("ftw", "standalone.rs", "unwind", "        leave(path, chain);\n", ""),
    ("ftw", "standalone.rs", "walk", "    if input.len() > MAX {\n        return Err(36);\n    }\n", ""),
    # A name outside the span, a string without its end, a template that is not as
    # before, and random bytes for another place.
    # The block of lio_listio: its size, its copy of the list, its header, and who frees it.
    ("aio", "standalone.rs", "aio_return", "*ptr_ref(cb.with_addr(cb.addr() + RESULT_OFFSET) as *const isize, Tracked(result))", "*ptr_ref(cb.with_addr(cb.addr() + RESULT_OFFSET) as *const isize, Tracked(result)) ^ 1"),
    ("aio", "standalone.rs", "aio_error", "visible_status(field.load(Acquire))", "field.load(Acquire)"),
    ("aio", "standalone.rs", "visible_status", "\n    raw & 0x7fff_ffff\n", "\n    raw & 0x3fff_ffff\n"),
    ("aio", "list.rs", "finished", "while i < count", "while i <= count"),
    ("aio", "list.rs", "gather", "let size = HEADER + count * 8;", "let size = HEADER + count * 4;"),
    ("aio", "list.rs", "gather", "if start == 0 || start > usize::MAX - size", "if start > usize::MAX - size"),
    ("aio", "list.rs", "gather", "let to = at.with_addr(start + HEADER)", "let to = at.with_addr(start + 72)"),
    ("aio", "list.rs", "gather", "Batch { event, count }", "Batch { event, count: count + 1 }"),
    ("aio", "list.rs", "gather", "caller::put(to, i, cb,", "caller::put(to, 0, cb,"),
    ("aio", "list.rs", "wait", "if cb.addr() != 0 {", "if i > 0 {"),
    ("aio", "list.rs", "wait", "        if i == count {\n            break;\n        }\n", ""),
    ("aio", "list.rs", "submit", "        if cb.addr() != 0 {", "        {"),
    ("aio", "list.rs", "submit", "held.rights = now;", ""),
    ("aio", "list.rs", "submit", "held.notice = Some(notice);", ""),
    ("aio", "list.rs", "wait", "caller::put(list, i, null_mut(), Ghost(count as int), Tracked(&mut held.list));", ""),
    ("aio", "list.rs", "attend", "        notify(&event, Tracked(notice.tracked_unwrap()));\n",
     "        notify(&event, Tracked(notice.tracked_unwrap()));\n        notify(&event, Tracked(notice.tracked_unwrap()));\n"),
    # From a review: an operation that begins twice, or that is looked at after its end; a
    # function that nobody gave; and a batch of nobody. The contracts before accepted them.
    ("aio", "list.rs", None, "", """fn begins_twice(cb: *mut Aiocb, right: Tracked<Operation>)
    requires cb@.addr != 0, right@.control() == cb, right@.idle(),
{
    let _ = begin(cb, right);
    let _ = begin(cb, right);
}"""),
    ("aio", "list.rs", None, "", """fn begins_again(cb: *mut Aiocb, right: Tracked<Operation>)
    requires cb@.addr != 0, right@.control() == cb, right@.idle(),
{
    let (started, Tracked(now)) = begin(cb, right);
    if started {
        let _ = begin(cb, Tracked(now.tracked_unwrap()));
    }
}"""),
    ("aio", "list.rs", None, "", """fn begins_another(cb: *mut Aiocb, other: *mut Aiocb, right: Tracked<Operation>)
    requires cb@.addr != 0, other@.addr != 0, right@.control() == cb, right@.idle(),
{
    let _ = begin(other, right);
}"""),
    ("aio", "list.rs", None, "", """fn before_the_begin(cb: *mut Aiocb, right: Tracked<Operation>)
    requires cb@.addr != 0, right@.control() == cb, right@.idle(),
{
    let _ = outcome(cb, right);
}"""),
    ("aio", "list.rs", None, "", """fn after_the_end(cb: *mut Aiocb, right: Tracked<Operation>)
    requires cb@.addr != 0, right@.control() == cb, !right@.idle(),
{
    let (e, Tracked(now)) = outcome(cb, right);
    if e != EINPROGRESS {
        let _ = outcome(cb, Tracked(now.tracked_unwrap()));
    }
}"""),
    ("aio", "list.rs", None, "", """fn sleeps_after_the_end(cb: *mut Aiocb, right: Tracked<Operation>)
    requires cb@.addr != 0, right@.control() == cb, !right@.idle(),
{
    let (e, Tracked(now)) = outcome(cb, right);
    if e != EINPROGRESS {
        let _ = sleep(&cb, Tracked(now.tracked_borrow()));
    }
}"""),
    ("aio", "list.rs", None, "", """fn tells_any(event: &SigEvent, notice: Tracked<Notice>) {
    notify(event, notice);
}"""),
    ("aio", "list.rs", None, "", """fn tells_twice(event: &SigEvent, notice: Tracked<Notice>)
    requires notice@.told() == *event,
{
    notify(event, notice);
    notify(event, notice);
}"""),
    ("aio", "list.rs", None, "", """fn other_event(at: *mut Batch, event: &SigEvent, held: Tracked<Held>)
    requires held@.whole(at), held@.submitted(), held@.tells(),
{
    let _ = delegate(at, event, held);
}"""),
    ("aio", "list.rs", None, "", """fn not_submitted(at: *mut Batch, event: &SigEvent, held: Tracked<Held>)
    requires held@.whole(at), held@.tells(), held@.head.value().event == Some(*event),
{
    let _ = delegate(at, event, held);
}"""),
    ("aio", "list.rs", None, "", """fn attended_twice(at: *mut Batch, held: Tracked<Held>)
    requires held@.whole(at), held@.submitted(), held@.tells(),
{
    unsafe { attend(at, held) };
    unsafe { attend(at, held) };
}"""),
    ("aio", "list.rs", "submit", "    if count < 0 {\n        return EINVAL;\n    }\n", ""),
    ("aio", "list.rs", "submit", "if event.addr() != 0 {", "if mode != 0 {"),
    ("aio", "list.rs", "submit", "        discard(at, Tracked(held));\n        return r;", "        discard(at, Tracked(held));\n        discard(at, Tracked(held));\n        return r;"),
    ("setxid", "standalone.rs", "larger", "next as usize * 4", "next as usize * 2"),
    ("setxid", "standalone.rs", "larger", "        if list.addr() == 0 {\n            return -1;\n        }\n", ""),
    ("setxid", "standalone.rs", "larger", "ask(user, gid, list, next,", "ask(user, gid, list, next + 1,"),
    ("setxid", "standalone.rs", "larger", "Some(next) if next <= 0x3fff_ffff => next,", "Some(next) => next,"),
    ("setxid", "standalone.rs", "larger", "        before = next;\n", ""),
    ("setxid", "standalone.rs", "larger", "        if answer.is_ok() {\n", "        unsafe { checked_release(list, Ghost(next as int * 4), Tracked(bytes), Tracked(right)) };\n        if answer.is_ok() {\n"),
    ("setxid", "standalone.rs", "larger", "assign(count, list,", "assign(next, list,"),
    ("setxid", "standalone.rs", "initgroups", "larger(user, gid, wanted, 32)", "larger(user, gid, wanted, 31)"),
    # From a review: groups that nobody wrote. The contracts before accepted it.
    ("setxid", "standalone.rs", None, "", """fn never_written() {
    let (list, Tracked(memory)) = request::<u8>(128);
    if list.addr() != 0 {
        let tracked (bytes, _right) = memory.tracked_unwrap();
        assign(32, list, Ghost(32), Tracked(&bytes));
    }
}"""),
    ("setxid", "standalone.rs", None, "", """unsafe fn above_the_count(user: *const c_char, list: *mut u8, bytes: Tracked<PointsToRaw>)
    requires user@.addr != 0, room(bytes@, list, 32),
{
    let Tracked(mut bytes) = bytes;
    if let Ok(count) = unsafe { ask(user, 0, list, 32, Tracked(&mut bytes)) } {
        if count < 32 {
            assign(count + 1, list, Ghost(32), Tracked(&bytes));
        }
    }
}"""),
    ("setxid", "standalone.rs", None, "", """unsafe fn after_a_failure(user: *const c_char, list: *mut u8, bytes: Tracked<PointsToRaw>)
    requires user@.addr != 0, room(bytes@, list, 32),
{
    let Tracked(mut bytes) = bytes;
    if unsafe { ask(user, 0, list, 32, Tracked(&mut bytes)) }.is_err() {
        assign(32, list, Ghost(32), Tracked(&bytes));
    }
}"""),
    ("setxid", "standalone.rs", None, "", """fn too_many(list: &[u32; 32]) {
    assign_array(33, list);
}"""),
    ("aio", "standalone.rs", "deadline", "clamped(sec + 1)", "clamped(sec)"),
    ("cryptmd5", "legacy.rs", "padding_position", "slot >= 56", "slot > 56"),
    ("cryptmd5", "legacy.rs", "finish", "clear(&mut buf, slot + 1, 56);", "clear(&mut buf, slot + 2, 56);"),
    ("cryptmd5", "legacy.rs", "step", "words[word & 15]", "words[word & 31]"),
    ("cryptmd5", "legacy.rs", "crypt", "    if key.len() > 30_000", "    if key.len() > 30_001"),
    ("cryptmd5", "legacy.rs", "crypt", "setting.char_at(1) != b'1' || ", ""),
    ("cryptmd5", "legacy.rs", "crypt", "while n < 8", "while n < 9"),
    ("cryptmd5", "legacy.rs", "formatted", "    line.push(b'$');\n", ""),
    ("cryptmd5", CRYPT + "common.rs", "encode", "{ c + 13 }", "{ c + 14 }"),
    ("cryptmd5", CRYPT + "common.rs", "push", "self.used += 1;", "self.used += 2;"),
    ("cryptmd5", CRYPT + "common.rs", "close", "self.push(0);", "self.push(46);"),
    ("cryptmd5", CRYPT + "digest.rs", "groups", "while i < places.len()", "while i <= places.len()"),
    ("cryptmd5", CRYPT + "digest.rs", "clear", "let mut i = from;", "let mut i = from + 1;"),
    ("cryptsha256", "standalone.rs", "pad_plan", "tail >= 56", "tail > 56"),
    ("cryptsha256", "standalone.rs", "schedule_indices", "(i - 2, ", "(i - 3, "),
    ("cryptsha256", "standalone.rs", "update", "let room = 64 - from;", "let room = 65 - from;"),
    ("cryptsha256", CRYPT + "sha.rs", "crypt", "key.len() > KEY_MAX", "key.len() >= KEY_MAX"),
    ("cryptsha256", CRYPT + "sha.rs", "digits", "d <= u64::MAX % 10", "d <= 9"),
    ("cryptsha256", CRYPT + "sha.rs", "digits", "        text.skip();\n", "        text.skip();\n        text.skip();\n"),
    ("cryptsha256", CRYPT + "sha.rs", "salt", "while n < SALT_MAX", "while n <= SALT_MAX"),
    ("cryptsha256", CRYPT + "sha.rs", "salt", "c == 0 || c == b'$'", "c == 0"),
    ("cryptsha256", CRYPT + "sha.rs", "salt", "c == b'\\n' || c == b':'", "c == b'\\n'"),
    ("cryptsha256", CRYPT + "sha.rs", "parse", "n <= ROUNDS_MAX as u64", "n < ROUNDS_MAX as u64"),
    ("cryptsha256", CRYPT + "sha.rs", "parse", "{ ROUNDS_MIN } else", "{ 1001 } else"),
    ("cryptsha256", CRYPT + "sha.rs", "parse", "text.char_at(0) != b'$'", "text.char_at(0) == 0"),
    ("cryptsha256", CRYPT + "sha.rs", "number", "if left < 10 {", "if left < 11 {"),
    ("cryptsha256", CRYPT + "sha.rs", "formatted", "        line.append(&WORD);\n", ""),
    ("cryptsha512", "standalone.rs", "pad_plan", "tail >= 112", "tail > 112"),
    ("cryptsha512", "standalone.rs", "schedule_indices", "i - 16)", "i - 17)"),
    ("cryptsha512", "standalone.rs", "finish", "clear(&mut block, from + 1, 112);", "clear(&mut block, from + 1, 111);"),
    ("crypt", "standalone.rs", "select", "setting.char_at(3) == b'$'", "third == b'$'"),
    ("crypt", "standalone.rs", "select", "    if kind == 0 { return Kind::Des; }\n", ""),
    ("crypt", "des.rs", "salt_bits", "signed - 59", "signed - 60"),
    ("crypt", "des.rs", "unsafe_salt", "ch == b'\\n' || ", ""),
    ("crypt", "des.rs", "field", "        if encode(value) != ch {\n            return None;\n        }\n", ""),
    ("crypt", "des.rs", "field", "unit *= 64;", "unit *= 32;"),
    ("crypt", "des.rs", "parse", "        if count == 0 {\n            return None;\n        }\n", ""),
    ("crypt", "des.rs", "parse", "Some((count, salt, 9))", "Some((count, salt, 10))"),
    ("crypt", "des.rs", "take", "if ch != 0 {", "if ch != 1 {"),
    ("crypt", "des.rs", "hash", "Line::new()", "Line { bytes: [0; 21], used: 1 }"),
    ("crypt", "des.rs", "nibble", "28 - 4 * place as u32", "28 - 5 * place as u32"),
    ("crypt", "des.rs", "cipher", "let low = (r >> 25)", "let low = (r >> 24)"),
    ("crypt", "des.rs", "cipher", "let groups = (pair &", "let groups = ((pair >> 1) &"),
    ("crypt", "des.rs", "gather", "look(bits, from + i,", "look(bits, from + i + 1,"),
    ("crypt", "blowfish.rs", "hash", "if log < least", "if log <= least"),
    ("crypt", "blowfish.rs", "hash", "        if c == 0 {\n            return None;\n        }\n", ""),
    ("crypt", "blowfish.rs", "hash", "text[HEAD - 1] = character", "text[HEAD - 2] = character"),
    ("crypt", "blowfish.rs", "value", "(48..=57).contains(&ch)", "(48..=58).contains(&ch)"),
    ("crypt", "blowfish.rs", "character", "{ v + 69 }", "{ v + 70 }"),
    ("crypt", "blowfish.rs", "expand", "if ch == 0 {", "if ch == 1 {"),
    ("crypt", "blowfish.rs", "salt_words", "i / 3 * 4 + i % 3", "i / 3 * 5 + i % 3"),
    ("temp", "entropy.rs", "gather", "EntropyStep::Failure(e)=>return Fill{errno:e,", "EntropyStep::Failure(e)=>return Fill{errno:0,"),
    ("temp", "entropy.rs", "gather", "let n=room.len();", "let n=checks::ENTROPY_CAP;"),
    ("temp", "entropy.rs", "gather", "done=next,", "done=n,"),
    ("temp", "checks.rs", "window", "need:n-done", "need:n"),
    ("temp", "checks.rs", "placeholders", "*at(t,p+5)", "*at(t,p+4)"),
    ("temp", "checks.rs", "placeholders", "*at(t,p+5)", "*at(t,p+6)"),
    ("temp", "checks.rs", "template_span", "let end=n-suffix as usize;", "let end=n;"),
    ("temp", "checks.rs", "replace", "t[p]=name[j];", "t[p]=name[0];"),
    ("temp", "tempfile.rs", "temporary", "template_span(template.len() - 1, suffix)", "template_span(template.len(), suffix)"),
    ("temp", "tempfile.rs", "temporary", "        checks::replace(template, &span, &checks::MARKS);\n", ""),
    ("temp", "tempfile.rs", "temporary", " if checks::placeholders(template, &span) => span,", " => span,"),
    ("temp", "tempfile.rs", "temporary", "                attempts = left;\n", ""),
    ("temp", "tempfile.rs", "temporary", "            if r >= 0 {", "            if r >= -1 {"),
    ("spawn", "actions.rs", "block", "ptr_mut_write(p, Tracked(&mut cell), Action {\n        next, ", "ptr_mut_write(p, Tracked(&mut cell), Action {\n        next: null_mut(), "),
    ("spawn", "actions.rs", "block", "caller::put(to, s.len(), 0,", "caller::put(to, s.len(), 1,"),
    ("spawn", "actions.rs", "block", "Some(s) => if s.len() < usize::MAX { s.len() + 1 }", "Some(s) => if s.len() < usize::MAX { s.len() }"),
    ("spawn", "actions.rs", "block", "if from == 0 || from > usize::MAX - size", "if from > usize::MAX - size"),
    ("spawn", "actions.rs", "block", "let to = p.with_addr(from + HEADER)", "let to = p.with_addr(from + HEADER + 1)"),
    ("spawn", "actions.rs", "add", "        ptr_mut_ref(last, Tracked(&mut old.cell)).prev = p;\n", ""),
    ("spawn", "actions.rs", "add", "    ptr_mut_write(head, Tracked(&mut list.head), p);\n", ""),
    ("spawn", "actions.rs", "destroy", "        p = next;\n", ""),
    ("spawn", "actions.rs", "destroy", "release(p, Ghost(size)", "release(next, Ghost(size)"),
    ("spawn", "actions.rs", "next", "at: after,", "at: at,"),
    ("spawn", "actions.rs", "new", "                at = next;\n", ""),
    ("spawn", "actions.rs", "path", "self.at.addr() + HEADER)", "self.at.addr() + 32)"),
    ("spawn", "child.rs", "act", "else if order.kind == CHDIR {", "else if order.kind != CHDIR {"),
    ("spawn", "child.rs", "act", "open(step.path(), order.flags, order.mode)", "open(step.path(), order.flags, order.kind); let fd = ask(59, to, 0, 0)"),
    ("spawn", "child.rs", "move_pipe", "ask(72, *write as usize, 1030, 0)", "ask(72, *write as usize, 5, 0)"),
    ("spawn", "child.rs", "sig_defaults", "while signal <= 64", "while signal <= 65"),
    ("spawn", "child.rs", "prepare", "ask(102, 0, 0, 0)", "ask(103, 0, 0, 0)"),
    ("spawn", "actions.rs", "init", "let head = field(a);", "let head = field(null_mut());"),
    ("spawn", "standalone.rs", "posix_spawn_file_actions_init", "actions::init(a, Tracked(slot));", "actions::init(ptr::null_mut(), Tracked(slot));"),
    ("spawn", "standalone.rs", "posix_spawnattr_getflags", "ptr_mut_write(out, Tracked(p), a.flags as i16)", "ptr_mut_write(ptr::null_mut(), Tracked(p), a.flags as i16)"),
    ("spawn", "child.rs", "sig_defaults", "let mut signal = 1u32;", "let mut signal = 0u32;"),
    ("avl", "standalone.rs", "twist", "tree::set_child(z, d, y,", "tree::set_child(z, d, x,"),
    ("avl", "standalone.rs", "twist", "tree::set_child(y, o, tree::child(z, d,", "tree::set_child(y, o, tree::child(z, o,"),
    ("avl", "standalone.rs", "rotate", "    nr != prior\n", "    nr > prior\n"),
    ("avl", "standalone.rs", "repair", "if r > l { 1usize }", "if r < l { 1usize }"),
    ("avl", "standalone.rs", "twist", "tree::set_height(z, nz,", "tree::set_height(z, nx,"),
    ("avl", "standalone.rs", "turn", "tree::set_child(y, o, x, ", "tree::set_child(y, d, x, "),
    ("avl", "standalone.rs", "repair", "if balanced(l, r) {", "if l == r {"),
    ("avl", "standalone.rs", "rotate", "ptr_mut_write(slot, Tracked(&mut *cell), z);", "ptr_mut_write(slot, Tracked(&mut *cell), y);"),
    ("avl", "standalone.rs", "insert", "let changed = changed && repair(slot, Tracked(&mut *cell), Tracked(&mut *tree));", ""),
    ("avl", "standalone.rs", "trace", "let k = side(c);", "let k = 1 - side(c);"),
    ("avl", "standalone.rs", "trace", "*caller::at_mut(path, depth) = k as u8;", "*caller::at_mut(path, depth) = (1 - k) as u8;"),
    ("avl", "standalone.rs", "trace", "if c == 0 {", "if c != 0 {"),
    ("avl", "standalone.rs", "insert", "let k = *caller::at(path, at) as usize;", "let k = *caller::at(path, at / 2) as usize;"),
    ("avl", "standalone.rs", "insert", "            ptr_mut_write(slot, Tracked(&mut *cell), p);\n", ""),
    ("avl", "standalone.rs", "find", "        let k = side(c);", "        let k = 1 - side(c);"),
    ("avl", "standalone.rs", "detach_max", "tree::child(x, 0, Tracked(&xc)));\n        proof", "tree::child(x, 1, Tracked(&xc)));\n        proof"),
    ("avl", "standalone.rs", "detach_max", "return (k, true);", "return (k, false);"),
    ("avl", "standalone.rs", "erase", "    tree::set_key(x, k, Tracked(&mut xc));\n", ""),
    ("avl", "standalone.rs", "erase", "changed && repair(slot, Tracked(&mut *cell), Tracked(&mut *tree)), Ghost(here)", "changed, Ghost(here)"),
    ("avl", "standalone.rs", "erase", "        ptr_mut_write(slot, Tracked(&mut *cell), tree::child(x, 1, Tracked(&xc)));\n", ""),
    ("avl", "standalone.rs", "destroy", "    heir.take(key, Tracked(&mut cell.key));\n    tree::discard(x, Tracked(cell));", "    tree::discard(x, Tracked(cell));\n    heir.take(key, Tracked(&mut cell.key));"),
    ("avl", "standalone.rs", "destroy", "    heir.take(key, Tracked(&mut cell.key));\n", "    heir.take(key, Tracked(&mut cell.key));\n    heir.take(key, Tracked(&mut cell.key));\n"),
    ("avl", "standalone.rs", "find", "by.compare(key, tree::key(x, Tracked(cell)), ", "by.compare(key, x as *mut u8 as Key, "),
    ("avl", "standalone.rs", "walk", "act.visit(x, 2, ", "act.visit(tree::child(x, 1, Tracked(cell)), 2, "),
    ("avl", "standalone.rs", "look", "    if slot.addr() == 0 {\n        return null_mut();\n    }\n", ""),
    ("avl", "standalone.rs", "search", "return null_mut();", "return key as N;"),
    ("avl", "tree.rs", "new", "    if a == 0 {\n        return (x, Tracked(None));\n    }\n", ""),
    ("avl", "tree.rs", "new", "ptr_mut_write(link(x, 1), Tracked(&mut second), null_mut());", ""),
    ("avl", "tree.rs", "set_child", "ptr_mut_write(link(x, k),", "ptr_mut_write(link(x, 0),"),
    ("avl", "tree.rs", "new", "heap::obtain::<Node>(NODE)", "heap::obtain::<Node>(24)"),
    ("search", "standalone.rs", "index", "h&mask}", "h}"),
    ("search", "standalone.rs", "search_r", "    ptr_mut_write(out, Tracked(cell), entry);\n", ""),
    ("search", "standalone.rs", "search_r", "if entry.addr() == 0 { 0 } else { 1 }", "if entry.addr() == 0 { 1 } else { 0 }"),
    ("search", "table.rs", "make", "if t.addr() == 0 { 0 } else { 1 }", "if t.addr() == 0 { -1 } else { 1 }"),
    ("search", "table.rs", "capacity", "    checked_span(n, 16)?;\n", ""),
    ("search", "table.rs", "create", "zeroed(len)", "zeroed(len - 1)"),
    ("search", "table.rs", "create", "        unsafe { heap::release(t, Ghost(24), Tracked(bytes), Tracked(right)) };\n        return (null_mut()", "        unsafe { heap::release(t, Ghost(24), Tracked(bytes), Tracked(right)) };\n        return (t"),
    ("search", "table.rs", "create", "    if data.addr() == 0 {", "    if false {"),
    ("search", "table.rs", "destroy", "    discard(v.entries, Ghost(v.len), Tracked(slots));\n    let tracked bytes = table.into_raw();", "    let tracked bytes = table.into_raw();\n    discard(v.entries, Ghost(v.len), Tracked(slots));\n    ptr_mut_write(t, Tracked(&mut table), v);"),
    ("search", "table.rs", "locate", "let mut step = 1;", "let mut step = 2;"),
    ("search", "table.rs", "locate", "index(h, len - 1)", "index(h, len)"),
    ("search", "table.rs", "locate", "p.addr() == 0 || same", "same"),
    ("search", "table.rs", "find", "    if taken {\n        return (at, Ghost(i));\n    }\n", ""),
    ("search", "table.rs", "find", "    if !new {\n        return (null_mut(), Ghost(0));\n    }\n", ""),
    ("search", "table.rs", "find", "if used <= threshold(len - 1)", "if used <= len"),
    ("search", "table.rs", "find", "        ptr_mut_ref(t, Tracked(&mut own.table)).used = used;\n", "        ptr_mut_ref(t, Tracked(&mut own.table)).used = len;\n"),
    ("search", "table.rs", "refill", "enter(Ghost(to), Ghost(new), at, e, Ghost(x.text), Ghost(n), Ghost(i), Tracked(&mut *slots));", ""),
    ("search", "table.rs", "refill", "if e.key.addr() != 0 {", "if e.key.addr() > 1 {"),
    ("search", "table.rs", "grow", "capacity(2 * used)", "capacity(0)"),
    ("search", "table.rs", "grow", "    discard(data, Ghost(len), Tracked(slots));\n", "    discard(to, Ghost(new), Tracked(slots));\n"),
    ("search", "table.rs", "grow", "Table { entries: to, len: new, used }", "Table { entries: to, len, used }"),
    ("search", "table.rs", "grow", "locate(to, new, k, hashed,", "locate(to, new, k, 0,"),
    ("search", "table.rs", "hash", "let mut h = 0;", "let mut h = 1;"),
    ("search", "table.rs", "same", "let y = b.char_at(i);", "let y = b.char_at(0);"),
    ("search", "table.rs", "find", "key(item.key, Tracked(&lent))", "key(item.data as Key, Tracked(&lent))"),
    # The bytes of a key are used longer than the program lends them, or taken for those of a
    # later key at the same place, or the table keeps a key that nobody gave it.
    ("search", "table.rs", None, "", """fn forever(p: Key, Tracked(lent): Tracked<&Lent>) -> (r: Text<'static, u8>)
    requires lent.at() == p,
{
    key(p, Tracked(lent))
}"""),
    ("search", "table.rs", None, "", """fn changed(p: Key, Tracked(first): Tracked<&Lent>, Tracked(next): Tracked<&Lent>)
    requires first.at() == p, next.at() == p,
{
    let a = hash(&key(p, Tracked(first)));
    let b = hash(&key(p, Tracked(next)));
    assert(a == b);
}"""),
    ("search", "table.rs", "find", "            added(a, a, i, x);\n            own.keys.enter(lent, x);\n", "            added(a, a, i, x);\n"),
    ("search", "table.rs", "free", "unsafe { kept(h) }", "unsafe { kept(null_mut()) }"),
    ("search", "table.rs", "search", "    if t.addr() == 0 {\n        set_errno(22);\n        return null_mut();\n    }\n", ""),
    ("search", "array.rs", "lend", "room: Ghost(room as int)", "room: Ghost(n)"),
    ("search", "array.rs", "lend", "Seq::new(n as nat,", "Seq::new(room as nat,"),
    ("search", "array.rs", "enter", "checked_span(n + 1, width)", "checked_span(n, width)"),
    ("search", "array.rs", "enter", "let at = a.at(n);", "let at = a.at(n + 1);"),
    ("search", "array.rs", "enter", "    if n == usize::MAX || ", "    if "),
    ("search", "array.rs", "first", "while i < n", "while i <= n"),
    ("search", "array.rs", "enter", "first(&a, n, &test)", "first(&a, n + 1, &test)"),
    ("search", "array.rs", "enter", "    test.store(&mut a, at);\n", ""),
    ("search", "array.rs", "enter", "n + 1, Ghost(n as int))", "n + 1, Ghost(n + 1))"),
    ("search", "array.rs", "first", "return (at, true, ", "return (at, false, "),
    ("search", "array.rs", "at", "self.base.addr() + i * self.width", "self.base.addr() + i"),
    ("glob", "path.rs", "write", "if slash&&end==MAX-1 {return None;}", ""),
    ("glob", "path.rs", "write", "        *at_mut(&mut self.bytes,MAX-1)=0;\n", ""),
    ("glob", "path.rs", "put", "requires at<MAX-1,", "requires at<MAX,"),
    ("glob", "path.rs", "prefix", "if fits(next,1) {", "if fits(next,0) {"),
    ("glob", "path.rs", "prefix", "if c==0 {return None;}", ""),
    ("glob", "path.rs", "component", "while start>at&&", "while start>0&&"),
    ("glob", "path.rs", "user_end", "while end<pattern.len()&&pattern[end]!=47", "while pattern[end]!=47"),
    ("glob", "lists.rs", "block", "let size=NODE+n+2;", "let size=NODE+n+1;"),
    ("glob", "lists.rs", "block", "if from==0||from>usize::MAX-size {return None;}", ""),
    ("glob", "lists.rs", "block", "if mark&&n!=0&&name[n-1]!=47 {", "if mark&&name[n-1]!=47 {"),
    ("glob", "lists.rs", "link", "        if self.count==0 {\n            self.head=p;\n        } else {", "        self.head=p;\n        if self.count!=0 {"),
    ("glob", "lists.rs", "discard", "            p=next;\n", ""),
    ("glob", "lists.rs", "publish", "base+self.len()<=old(to).all().len()", "base+self.len()<=old(to).all().len()+1"),
    ("glob", "lists.rs", "push", "Frame{prev:self.top,", "Frame{prev:p,"),
    ("glob", "lists.rs", "pop", "        self.top=frame.prev;\n", ""),
    ("glob", "tree.rs", "visit", "pattern,from),end-from)", "pattern,from),end)"),
    ("glob", "tree.rs", "visit", "stack.push(dir,part,end,at,", "stack.push(dir,part,end+1,at,"),
    ("glob", "tree.rs", "search", "path.write(frame.pos,text,false)", "path.write(frame.pos,text,true).map(|a| a+1)"),
    ("glob", "standalone.rs", "clear", "requires n<=old(slots).all().len(),", ""),
    ("glob", "system.rs", "stop", "wanted||self.always", "wanted"),
    ("glob", "system.rs", "stop", "None=>false", "None=>true"),
    # A record of the kernel, and the list of scandir.
    ("dirfd", "checks.rs", "record", "if len <= HEADER || len > DIR_CAP || len % 8 != 0 || len > filled - cursor {", "if len <= HEADER || len > DIR_CAP || len % 8 != 0 {"),
    ("dirfd", "checks.rs", "record", "if p == name_at { return None; }", ""),
    ("dirfd", "checks.rs", "little_i64", "requires at + 8 <= b.len(),", "requires at + 7 <= b.len(),"),
    ("dirfd", "checks.rs", "fetch", "else if r <= DIR_CAP { Fetch::Filled(r) }", "else if r <= DIR_CAP + 1 { Fetch::Filled(r) }"),
    ("dirfd", "directory.rs", "next", "                state::refill(meta, n);\n", ""),
    ("dirfd", "directory.rs", "next", "Some((pos, record.len))", "Some((pos, record.next))"),
    ("dirfd", "names.rs", "enlarge", "heap::resize(self.data,new*8,", "heap::resize(self.data,new*4,"),
    ("dirfd", "names.rs", "push", "if self.len==self.cap&&!self.enlarge()", "if self.len>self.cap&&!self.enlarge()"),
    ("dirfd", "names.rs", "push", "if self.len==LIMIT {return 75;}", ""),
    ("dirfd", "names.rs", "discard", "            list.len-=1;\n", ""),
    ("dirfd", "names.rs", "discard", "&mut list.cap", "&mut list.len"),
    ("dirfd", "scan.rs", "collect", "head(tail(bytes.0.as_slice(), at), n)", "head(tail(bytes.0.as_slice(), at), n + 1)"),
    # Bytes without an end for the function of the C caller, and an entry that is not aligned.
    ("dirfd", "scan.rs", None, "", """fn no_entry(choice: &Choice) -> bool {
    let bytes = Buffer([1u8; crate::checks::DIR_CAP]);
    choice.takes(&bytes, 0, Ghost(257))
}"""),
    ("dirfd", "scan.rs", "collect", "Ghost(n as int)", "Ghost(n + 8)"),
    ("dirfd", "checks.rs", "record", "|| cursor % 8 != 0 ", ""),
    ("timezone", "standalone.rs", "unchanged", "if new==0 {return i>0;}", ""),
    ("timezone", "tzif.rs", "upper_bound", "if e<=t {", "if e<t {"),
    ("timezone", "tzif.rs", "historical_wall_band", "if t-ty.east<time_at", "if t-ty.east<=time_at"),
    ("timezone", "tzif.rs", "file_type", "let after=if !local {", "let after=if local {"),
    ("timezone", "tzif.rs", "band_type", "if prev.dst!=now.dst {", "if prev.dst==now.dst {"),
    ("timezone", "tzif.rs", "layout", "second.is_none() && h.version==0", "second.is_none()"),
    ("timezone", "standalone.rs", "unchanged", "while i<key.len()", "while i<=key.len()"),
    # A character behind the terminator.
    ("velc-base", "caller.rs", "char_at", "requires i <= self.rest().len(),", "requires i <= self.rest().len() + 1,"),
    ("scan", "item.rs", "read/2", "if b==0 {return -1;}", "if b==1 {return -1;}"),
    ("stdio", "float80_decimal.rs", "seed_limb", "scaled % SEED_UNIT", "fraction % SEED_UNIT"),
    ("stdio", "float_fmt.rs", "emit", "requires 0<=old(self).amount()<48,", "requires 0<=old(self).amount(),"),
    ("stdio", "float_fmt.rs", "exponent", "if e>=10000 {self.emit(b'0'+(e/10000) as u8);}", "self.emit(b'0'+(e/10000) as u8);self.emit(b'0');"),
    ("stdio", "float_fmt.rs", "render_hex", "(frac<<(52-leading),", "(frac<<(53-leading),"),
    ("stdio", "float_fmt.rs", "render_hex", "out.places(precision,13)", "out.places(precision,17)"),
    ("stdio", "float_fmt.rs", "hex_text", "(digit&15) as u8", "digit as u8"),
    ("stdio", "float_fmt.rs", "hex_text", "places-i", "places-i-1"),
    ("stdio", "float_fmt.rs", "render_into", "out.ordinary=raw!=0x7ff;", "out.ordinary=true;"),
    ("stdio", "fragments.rs", "leading_group", "(whole - 1) % 9 + 1", "(whole - 1) % 8 + 1"),
    ("stdio", "fragments.rs", "aligned_rest", "part + 9", "part + 8"),
    ("stdio", "fragments.rs", "next_group", "left < 9", "left < 8"),
    ("stdio", "fragments.rs", "hexadecimal", "end-used+zeros", "end-used"),
    ("stdio", "fragments.rs", "hexadecimal", "while used>0 && *at(all,used-1)==b'0'", "while *at(all,used-1)==b'0'"),
    ("stdio", "stdio.rs", "float_parts", "if sign.len()!=0 {", "{"),
    ("stdio", "stdio.rs", "float_parts", "let rest=tail(text,2);", "let rest=tail(text,3);"),
    ("stdio", "stdio.rs", "float_parts", "let long=out.begin(pad+content)?;", "let long=false;"),
    ("stdio", "stdio.rs", "float_parts", "!rep.ordinary ==> rep.zeros==0,", ""),
    ("stdio", "stdio.rs", "double_parts", "requires sp.fits(),", ""),
    ("stdio", "float80_decimal.rs", "shifted_limb", "+c as u64", ""),
    ("stdio", "float80_decimal.rs", "halved_limb", "(limb >> sh) + carry", "(limb >> sh)"),
    ("stdio", "float80_decimal.rs", "kept_limbs", "/ 9 }", "/ 10 }"),
    ("stdio", "float80_decimal.rs", "round_place", "3 => 1_000_000", "3 => 10_000_000"),
    ("stdio", "float80_decimal.rs", "residue", "rest == half { 5 }", "rest == half { 6 }"),
    ("stdio", "float80_decimal.rs", "decimal_carry", "kept+step", "value+step"),
    ("stdio", "float80_decimal.rs", "limb_text", "(48 + d / 10)", "(48 + d % 10)"),
    ("stdio", "float80_decimal.rs", "decimal_cut", "{p+exp+1}", "{p+exp}"),
    ("stdio", "float80_decimal.rs", "decimal_notation", "{ form==b'e'||form==b'g'&&(exp< -4||p<=exp) }",
     "{ form==b'e'||form==b'g'&&(exp< -5||p<=exp) }"),
    ("netdb", "res_state.rs", "res_init", "\n    0\n", "\n    1\n"),
    ("netdb", "reference_empty.rs", "sethostent", "{}", "{ assert(_stay >= 0); }"),
    ("netdb", "hostent.rs", "forward_width", "{ 16 }", "{ 4 }"),
    ("netdb", "hostent.rs", "translate", "_=>(74,3)", "_=>(0,1)"),
    ("netdb", "hostent.rs", "layout", "after+name+1+8+w", "after+name+8+w"),
    ("netdb", "hostent.rs", "numeric_name_end", "return Some(at);", "return Some(at - 1);"),
    ("netdb", "hostent.rs", "reverse_name_fits", "bytes < cap - name", "bytes <= cap - name"),
    ("netdb", "service.rs", "space", "b>=9", "b>=10"),
    ("netdb", "service.rs", "fits", "bytes<avail", "bytes<=avail"),
    ("netdb", "service.rs", "swap", "lo*256+hi", "hi*256+lo"),
    ("netdb", "service.rs", "at_token", "if at!=0 {", "if at>1 {"),
    ("netdb", "service.rs", "open_name_errno", "r==13 {2}", "r==14 {2}"),
    ("velc-base", "raw_checks.rs", None, "c:(flags | LARGEFILE) as usize,d:mode as usize",
     "c:(flags | LARGEFILE) as usize,d:0"),
    ("regex", "bounds.rs", "scratch", "(paths + 1).checked_mul(width)", "paths.checked_mul(width)"),
    ("regex", "bounds.rs", "scratch", "states > usize::MAX / 2", "states >= usize::MAX / 2"),
    ("regex", "bounds.rs", "char_advance", "Some(p + w as usize)", "Some(p + 1)"),
    ("regex", "bounds.rs", "regex_range", "a <= x && x <= b", "a < x && x <= b"),
    ("regex", "bounds.rs", "gap", "(None, max + 1)", "(None, next)"),
    ("regex", "bounds.rs", "take_result_len", "{ n - 1 }", "{ n }"),
    ("regex", "bounds.rs", "child", "Some(2 * i + 1)", "Some(2 * i + 2)"),
    ("regex", "bounds.rs", "accum", "n <= 255", "n <= 256"),
    # The memory of a buffer: sizes and bounds, the order of the updates, and
    # the right to a block that `realloc` or `free` took.
    ("ifaddr", "lists.rs", "fit", "if data.len() > IFNAMSIZ {", "if data.len() > IFNAMSIZ + 1 {"),
    ("ifaddr", "lists.rs", "append", "let size = SIZE + extra;", "let size = SIZE;"),
    ("ifaddr", "lists.rs", "append", "Last { at: p,", "Last { at: self.first as *mut Storage,"),
    ("ifaddr", "lists.rs", "tie", "        if self.at.addr() == 0 {\n            return false;\n        }\n", ""),
    ("ifaddr", "lists.rs", "text", "if n <= IFNAMSIZ { n }", "if n <= IFNAMSIZ + 1 { n }"),
    ("ifaddr", "lists.rs", "table", "let size = records + bytes;", "let size = records;"),
    ("ifaddr", "lists.rs", "table", "text.set(used + name.len(), 0);", "text.set(used + name.len() + 1, 0);"),
    ("ifaddr", "lists.rs", "table", "let records = (n + 1) * 16;", "let records = n * 16;"),
    ("ifaddr", "lists.rs", "cut", "        if b == 0 {\n            break;\n        }\n", ""),
    ("getopt", "standalone.rs", "kind", "if first!=45 {return option_class(first,0,0);}", ""),
    ("getopt", "standalone.rs", "token_width", "if b==0 || b==61", "if b==61"),
    ("getopt", "standalone.rs", "prefix_kind", "one==0 || ", ""),
    ("getopt", "standalone.rs", "prefix_kind", "*right.peek()==0 {2}", "*left.peek()==0 {2}"),
    ("getopt", "standalone.rs", "occurs", "while *left.peek()!=0", "while true"),
    ("getopt", "standalone.rs", "permute", "let mut done=resume;", "let mut done=skipped;"),
    ("getopt", "standalone.rs", "permute", "while done<n\n", "while done<=n\n"),
    ("getopt", "standalone.rs", "permute", "*at_mut(list,to)=one;", "*at_mut(list,done)=one;"),
    ("accounts", "utmp.rs", "updwtmpx", "{}", "{ assert(_file.addr() != 0); }"),
    ("accounts", "records.rs", "fields", "next = behind;", "next = cut;"),
    # A line is freed once.
    ("accounts", "records.rs", "drop", "            self.data = ptr::null_mut();\n", ""),
    # A line at the last address, and one at null.
    ("accounts", "records.rs", None, "", """fn last_line(data: *mut u8)
    requires data@.addr == usize::MAX,
{
    let _ = unsafe { Line::new(data, 2, 2) };
}"""),
    ("accounts", "records.rs", None, "", """fn null_line(data: *mut u8)
    requires data@.addr == 0,
{
    let _ = unsafe { given(data, 1) };
}"""),
    ("accounts", "records.rs", "drop", "unsafe { heap::discard(data, self.size, Tracked(right)) }",
     "unsafe { heap::discard(data, self.size, Tracked(right)); heap::discard(data, self.size, Tracked(right)) }"),
    ("accounts", "records.rs", "drop", "if data.addr() != 0 {", "if true {"),
    # A sealed mapping is not written, and no command of fcntl takes a pointer.
    ("cat", "standalone.rs", "seal", "  Some(Handle{", "  let _=own.body();\n  Some(Handle{"),
    ("cat", "standalone.rs", "seal", "   own.unmap();", "   let _=own.body();\n   own.unmap();"),
    ("net_unit", "sockets.rs", "install_flags", "control(fd, 2, 1);", "control(fd, 5, 1);"),
    ("search", "standalone.rs", "insque", "Node { next, prev: p }", "Node { next, prev: item }"),
    ("search", "standalone.rs", "insque", "if next_present {", "if prev_present {"),
    ("search", "standalone.rs", "remque", "tracked_borrow_mut(next))).prev = prev;", "tracked_borrow_mut(next))).prev = item;"),
    ("search", "standalone.rs", "remque", "tracked_borrow_mut(prev))).next = next;", "tracked_borrow_mut(prev))).prev = next;"),
    ("intparse", "standalone.rs", "a64l", "s as *const u8, i, Ghost", "s as *const u8, i + 1, Ghost"),
    ("wctype", "standalone.rs", "unpack", "(prev >> 8) + 1", "prev >> 8"),
    ("wctype", "standalone.rs", "unpack", "get((end & 255) as usize)", "get((end & 127) as usize)"),
    ("wctype", "standalone.rs", "unpack", "mask as u32, lower, upper", "mask as u32, upper, lower"),
    ("wctype", "standalone.rs", "wctype", "Ghost(extent(*bytes))", "Ghost(extent(*bytes) + 1)"),
    ("wctype", "fnlocale.rs", "at", "i < p.len()", "i <= p.len()"),
    ("wctype", "fnlocale.rs", "class_word", "at(p, base + 2), 0]", "at(p, base + 1), 0]"),
    ("wctype", "fnlocale.rs", "class_name", "k, l, m, n, o, z]", "k, l, m, n, o, z ^ 1]"),
    ("wctype", "fnlocale.rs", "plain_tokens", "|| b == stop ||", "|| b == b':' ||"),
    ("wctype", "fnlocale.rs", "suffix_run", "width + (end - start)", "width + end"),
    ("wctype", "fnlocale.rs", "simple_range", "Some(hit != invert)", "Some(hit)"),
    ("wctype", "fnlocale.rs", "ascii_range_letter", "let lower = b | 32;", "let lower = b | 16;"),
    ("wctype", "fnlocale.rs", "literal_prefix", "|| b == b'*' ||", "|| b == b':' ||"),
    ("wctype", "fnlocale.rs", "literal_prefix", "c != 0 && c < 128", "c != 0 && c <= 128"),
    ("wctype", "fnlocale.rs", "literal_prefix", "!folding && c != 0", "folding && c != 0"),
    ("wctype", "fnlocale.rs", "direct_literal", "if w == c { return Some(true); }", "if w != c { return Some(true); }"),
    ("wctype", "fnlocale.rs", "fold_row", "if up == c", "if up != c"),
    ("wctype", "fnlocale.rs", "input_views", "caller::pointing(s as *mut u8),", ""),
    ("wctype", "fnlocale.rs", "special", "== b']' { return Some((k, j)); }", "== b'[' { return Some((k, j)); }"),
    ("wctype", "fnlocale.rs", "set_end", "i == 1 && kind == b':'", "i == 1 && kind == b'.'"),
    ("wctype", "fnlocale.rs", "set_end", "} else {\n            i += 1;\n        }", "} else {\n            i += 0;\n        }"),
    ("velc-c", "stdlib.rs", "rand", "rng::rand(velc_lock::threads::MODE.threaded())", "!rng::rand(velc_lock::threads::MODE.threaded())"),
    ("velc-c", "stdlib.rs", "getsubopt", "Tracked(out), Ghost(n), Tracked(bytes)", "Tracked(out), Ghost(n + 1), Tracked(bytes)"),
    ("velc-misc", "subopt.rs", "match_key", "b.char_at(m)==61", "b.char_at(m)==44"),
    ("velc-misc", "subopt.rs", "getsubopt", "if found {", "if !found {"),
    ("velc-misc", "subopt.rs", "getsubopt", "caller::look(keys, i,", "caller::look(keys, i + 1,"),
    ("velc-misc", "subopt.rs", "getsubopt", "caller::put(p, at, 0,", "caller::put(p, at, 44,"),
    ("velc-misc", "subopt.rs", "getsubopt", "p.with_addr(p.addr() + v)", "p.with_addr(p.addr() + v + 1)"),
    ("mntent", "standalone.rs", "hasmntopt", "p.with_addr(p.addr() + i)", "p.with_addr(p.addr() + i + 1)"),
    ("mntent", "standalone.rs", "hasmntopt", "Ghost(k), Tracked(name)", "Ghost(n), Tracked(name)"),
    ("mntent", "standalone.rs", "token", "if stop(c){break;}", "if c==32{break;}"),
    ("mntent", "standalone.rs", "fields", "token(b,b1)", "token(b,a)"),
    ("mntent", "standalone.rs", "prefix", "if k>n-i", "if k>=n-i"),
    ("mntent", "standalone.rs", "locate", "if option_delim(c)", "if option_delim(c) || c==45"),
    ("mntent", "standalone.rs", "locate", "if option_delim(c)", "if option_delim(c) && c!=61"),
    ("mntent", "standalone.rs", "locate", "if i==n{return None;}", "if i==n || i==0{return None;}"),
    ("mntent", "standalone.rs", "locate", "if candidate && prefix(", "if prefix("),
    ("mntent", "standalone.rs", "hasmntopt", "            answer\n", "            ptr::null_mut()\n"),
    ("velc-os", "rng.rs", "rand_r", "*seed = next;", ""),
    ("dirfd", "directory.rs", "dirfd", "state::descriptor(d)", "d.pos"),
    ("dirfd", "directory.rs", "telldir", "state::position(d)", "d.end as i64"),
    ("civil", "standalone.rs", "write_year", "b[22]=0; 23", "b[22]=0; 22"),
    ("civil", "standalone.rs", "publish_time", "while i < used", "while i + 1 < used"),
    ("civil", "standalone.rs", "__year_to_secs", "if is_leap.addr() != 0", "if is_leap.addr() == 0"),
    ("civil", "standalone.rs", "__year_to_secs", "Tracked(slot.tracked_borrow_mut()), leap", "Tracked(slot.tracked_borrow_mut()), 0"),
    ("civil", "standalone.rs", "__year_to_secs", "None => 0,", "None => 1,"),
    ("makeshim", "standalone.rs", "ctermid", "if out.addr() == 0", "if out.addr() != 0"),
    ("makeshim", "standalone.rs", "ctermid", "Tracked(slot.tracked_borrow_mut()), ctermid_bytes()", "Tracked(slot.tracked_borrow_mut()), [0; 9]"),
    ("civil", "standalone.rs", "__month_to_secs", "legacy_month(month, is_leap)", "legacy_month(month, 0)"),
    ("net_unit", "legacy.rs", "read_dots", "unsigned(&text,0)", "unsigned(&text,1)"),
    ("accounts", "records.rs", "inside", "cut <= last || ", ""),
    ("accounts", "records.rs", "inside", " || cut >= n ", " "),
    ("accounts", "records.rs", "end", "if !inside(&cuts, s.len()) { return None; }", ""),
    ("accounts", "records.rs", "passwd", "area.at(at[3])", "area.at(at[3] + 1)"),
    ("accounts", "records.rs", "list", "while k < count", "while k <= count"),
    ("accounts", "records.rs", "list", "            }\n            j += 1;\n", "            }\n            j += 2;\n"),
    ("accounts", "records.rs", "list", "slots.set(k, area.at(j + 1));", "slots.set(k + 1, area.at(j + 1));"),
    ("accounts", "records.rs", "shadow", "b >= line.len()", "b > line.len()"),
    ("accounts", "records.rs", "login", "if !login_fits(name.len(), out.len()) { return 34; }", ""),
    ("accounts", "records.rs", "add", "count: next, most", "count: 0, most"),
    ("mntent", "standalone.rs", "unescape", "if n>3{", "if n>1{"),
    ("mntent", "standalone.rs", "unescape", " while i<to\n", " while i<=to\n"),
    ("mntent", "standalone.rs", "unescape", " *at_mut(line,j)=0;\n", ""),
    ("mntent", "standalone.rs", "separate", "*at_mut(line,f[7])=0;", "*at_mut(line,f[7]+1)=0;"),
    ("mntent", "standalone.rs", "separate", "unescape(line,f[2],f[3])", "unescape(line,f[3],f[2])"),
    # Arrays and strings that would wrap, or be at null, where a function takes the word of its caller.
    ("cat", "standalone.rs", None, "", """fn last_handle(at: *mut u8)
    requires at@.addr == usize::MAX,
    ensures false,
{
    let _ = unsafe { Handle::given(at) }.bytes();
}"""),
    ("env", "decisions.rs", None, "", """fn last_environment(e: *mut *mut u8)
    requires e@.addr == usize::MAX,
    ensures false,
{
    broadcast use {vstd::layout::layout_of_primitives, vstd::layout::layout_of_references_and_pointers_for_sized_types};
    let (v, _, _) = unsafe { environment(e) };
    assert((v@.len() + 1) * crate::caller::width::<*mut u8>() >= 8) by (nonlinear_arith)
        requires crate::caller::width::<*mut u8>() == 8;
}"""),
    ("regex", "chars.rs", None, "", """fn null_string(p: *const c_char)
    requires p@.addr == 0,
    ensures false,
{
    broadcast use vstd::layout::layout_of_primitives;
    let (_, _, Tracked(text)) = unsafe { string(p) };
    proof { text.bytes.tracked_borrow(0).is_nonnull(); }
}"""),
    ("regex", "room.rs", None, "", """fn last_room(data: *mut u8)
    requires data@.addr == usize::MAX,
    ensures false,
{
    broadcast use vstd::layout::layout_of_primitives;
    let _ = unsafe { lend(data, 2) };
    assert(2 * width::<u8>() == 2);
}"""),
    ("ldso", "records.rs", None, "", """fn last_stack(at: *const usize)
    requires at@.addr == usize::MAX,
    ensures false,
{
    broadcast use vstd::layout::layout_of_primitives;
    let (n, _) = unsafe { process(at) };
    assert(n@ * vstd::layout::size_of::<usize>() >= 8) by (nonlinear_arith)
        requires n@ >= 1, vstd::layout::size_of::<usize>() == 8;
}"""),
    ("ldso", "records.rs", None, "", """fn last_headers(at: *const u8)
    requires at@.addr == usize::MAX,
    ensures false,
{
    broadcast use vstd::layout::layout_of_primitives;
    let (n, _) = unsafe { headers(at, 1, 56) };
    assert(n@ * vstd::layout::size_of::<u8>() == n@) by (nonlinear_arith)
        requires vstd::layout::size_of::<u8>() == 1;
}"""),
    ("ldso", "tables.rs", None, "", """fn last_text(p: *const u8)
    requires p@.addr == usize::MAX,
    ensures false,
{
    broadcast use vstd::layout::layout_of_primitives;
    let (n, _) = unsafe { string(p) };
    assert(n@ * vstd::layout::size_of::<u8>() == n@) by (nonlinear_arith)
        requires vstd::layout::size_of::<u8>() == 1;
}"""),
    ("ldso", "tables.rs", None, "", """fn last_table(t: &Tables)
    requires t.strings@.addr == usize::MAX,
    ensures false,
{
    broadcast use vstd::layout::layout_of_primitives;
    let i = unsafe { image(t) };
    let ghost n = i@.bytes;
    assert(n * vstd::layout::size_of::<u8>() == n) by (nonlinear_arith)
        requires vstd::layout::size_of::<u8>() == 1;
}"""),
    # A block that is given back twice, with cells of another one or with none, and one
    # that is said to be longer or shorter.
    ("ldso", "shelf.rs", None, "", """fn twice(at: *mut u64, Ghost(n): Ghost<int>, row: Tracked<Row<u64>>, other: Tracked<Row<u64>>, block: Tracked<Block>)
    requires block@.is_of(at, n), row@.holds(at as *const u64, n), other@.holds(at as *const u64, n),
{
    give(at, Ghost(n), row, block);
    give(at, Ghost(n), other, block);
}"""),
    ("ldso", "shelf.rs", None, "", """fn same_cells(at: *mut u64, Ghost(n): Ghost<int>, row: Tracked<Row<u64>>, one: Tracked<Block>, two: Tracked<Block>)
    requires one@.is_of(at, n), two@.is_of(at, n), row@.holds(at as *const u64, n),
{
    give(at, Ghost(n), row, one);
    give(at, Ghost(n), row, two);
}"""),
    ("ldso", "shelf.rs", None, "", """fn others(at: *mut u64, to: *mut u64, Ghost(n): Ghost<int>, row: Tracked<Row<u64>>, block: Tracked<Block>)
    requires block@.is_of(at, n), 0 < n, row@.holds(to as *const u64, n), to@.addr != at@.addr,
{
    give(at, Ghost(n), row, block);
}"""),
    ("ldso", "shelf.rs", None, "", """fn right_of_another(at: *mut u64, to: *mut u64, Ghost(n): Ghost<int>, row: Tracked<Row<u64>>, block: Tracked<Block>)
    requires block@.is_of(at, n), 0 < n, row@.holds(to as *const u64, n), to@.addr != at@.addr,
{
    give(to, Ghost(n), row, block);
}"""),
    ("ldso", "shelf.rs", None, "", """fn without_cells(at: *mut u64, Ghost(n): Ghost<int>, block: Tracked<Block>)
    requires block@.is_of(at, n), 0 < n,
{
    give(at, Ghost(n), Tracked(Row::nothing()), block);
}"""),
    ("ldso", "shelf.rs", None, "", """fn as_empty(at: *mut u64, Ghost(n): Ghost<int>, block: Tracked<Block>)
    requires block@.is_of(at, n), 0 < n,
{
    broadcast use vstd::layout::layout_of_primitives;
    give(at, Ghost(0), Tracked(Row::nothing()), block);
}"""),
    ("ldso", "shelf.rs", None, "&& r.2@.is_of(r.0, room as int)", ""),
    # An array with a cell that nobody gave a value.
    ("ldso", "shelf.rs", None, "", """fn unset(at: *mut u8, row: Tracked<Row<u8>>)
    requires
        at@.addr + 1 <= usize::MAX, row@.cells.dom().contains(0),
        row@.cells[0].ptr() == super::memory::place(at as *const u8, 0),
{
    let mut s = Shelf { at, room: 1, used: 0, own: false, row, block: Tracked(None) };
    let _ = s.all();
}"""),
    ("ldso", "tables.rs", None, "", """fn high_symbol(t: &Tables)
    requires placed(*t),
{
    let _ = unsafe { image_with(t, 0x1_0000_0000) };
}"""),
    ("env", "decisions.rs", "name", "b==b'=' || b==0{return", "b==b'='{return"),
    ("env", "decisions.rs", "matches", "if i==n{return c==b'=';}", "if i==n{return true;}"),
    ("env", "decisions.rs", "matches", "        b.skip();\n", ""),
    ("env", "decisions.rs", "count", "if self.at.addr()==0{return 0;}", ""),
    ("env", "decisions.rs", "first", "Ghost(v[i as int].1.len() as int),", "Ghost(v[from as int].1.len() as int),"),
    ("env", "decisions.rs", "first", "self.names.borrow().tracked_borrow(i as int)", "self.names.borrow().tracked_borrow(from as int)"),
    ("env", "decisions.rs", "compact", "if w<i {put(e,w,ptr::null_mut()", "if w>i {put(e,w,ptr::null_mut()"),
    ("env", "decisions.rs", "compact", "if w<i {put(e,w,p,", "if w<i {put(e,i,p,"),
    ("env", "decisions.rs", "compact", "            w=next;\n", "            w=i;\n"),
    ("env", "decisions.rs", "replace", "put(self.at,i,p,", "put(self.at,0,p,"),
    ("env", "decisions.rs", "append", "heap::array::<*mut u8>(n+2)", "heap::array::<*mut u8>(n+1)"),
    ("env", "decisions.rs", "append", "if e.addr()==0 {return None;}", ""),
    ("env", "decisions.rs", "append", "load(self.at,i,", "load(self.at,0,"),
    ("env", "decisions.rs", "append", "put(e,n+1,ptr::null_mut()", "put(e,n,ptr::null_mut()"),
    ("env", "decisions.rs", "assemble", "allocation(name.len(),value.len(),8)", "allocation(name.len(),value.len(),7)"),
    ("env", "decisions.rs", "assemble", "text.copy_at(name.len()+1,value);", "text.copy_at(name.len(),value);"),
    # What the token without a tie to its address allowed: a read or a write at a place
    # for which there is no permission, a permission used twice, a copy from nowhere.
    ("env", "decisions.rs", "load", "at(e,i),Tracked(cells", "at(e,0),Tracked(cells"),
    ("env", "decisions.rs", "put", "at(e,i),Tracked(&mut one)", "at(e,0),Tracked(&mut one)"),
    ("env", "decisions.rs", "put", "proof {cells.map.tracked_insert(i as int,one);}", ""),
    ("env", "decisions.rs", "matches", "requires 0<n<=k.rest().len()", "requires 0<n"),
    ("env", "decisions.rs", "append", "n>0 ==> listed(old,self.at,v),holds", "holds"),
    ("velc-base", "gate.rs", "error", "if raw >= usize::MAX - 4094", "if raw > usize::MAX - 4094"),
    ("velc-base", "gate.rs", "error", "(usize::MAX - raw + 1) as i32", "(usize::MAX - raw) as i32"),
    ("velc-base", "gate.rs", "word", "-1i64 - v as i64", "0i64 - v as i64"),
    ("velc-base", "gate.rs", "word", "if v >= 0 { v as usize }", "if v >= -1 { v as usize }"),
    ("velc-base", "block.rs", "grown", "new < need { need }", "new < need { new }"),
    ("velc-base", "block.rs", "grow", "new * size_of::<T>()", "new"),
    ("velc-base", "block.rs", "grow", "isize::MAX as usize / size_of::<T>()", "usize::MAX"),
    ("velc-base", "block.rs", "grow", "size_of::<T>() == 0 || align_of::<T>() > ALIGNMENT", "size_of::<T>() == 0"),
    ("velc-base", "block.rs", "grow", "if *cap == 0 { core::ptr::null_mut() }", "if *cap == 1 { core::ptr::null_mut() }"),
    ("velc-base", "block.rs", "grow", "let Some(moved) = NonNull::new(moved) else { return Err(SPACE); };\n    *data = moved;\n    *cap = new;",
     "*cap = new;\n    let Some(moved) = NonNull::new(moved) else { return Err(SPACE); };\n    *data = moved;"),
    ("velc-base", "block.rs", "grow", "else { return Err(SPACE); };\n    *data", "else { return Ok(()); };\n    *data"),
    ("velc-base", "block.rs", "grow", "    *data = moved;\n", ""),
    ("velc-base", "heap.rs", "at/2", "i * size_of::<T>()", "i"),
    ("velc-base", "heap.rs", "give_back", "    *cap = 0;\n", ""),
    ("velc-base", "heap.rs", "give_back", "vstd::modes::tracked_swap(block, &mut all);", ""),
    ("velc-base", "buffer.rs", "new", "len: 0, cap: 0", "len: 0, cap: 1"),
    ("velc-base", "buffer.rs", "filled", "buf.len = len;", "buf.len = buf.cap;"),
    ("velc-base", "buffer.rs", "filled", "buf.reserve(len)?;", "buf.reserve(len - 1)?;"),
    ("velc-base", "buffer.rs", "reserve", "if need <= self.cap {", "if need <= self.cap + 1 {"),
    ("velc-base", "buffer.rs", "push", "write(self.data, self.len, value", "write(self.data, self.len + 1, value"),
    ("velc-base", "buffer.rs", "push", "if room.is_ok() {", "if true {"),
    ("velc-base", "buffer.rs", "push", "unsafe { write(self.data, self.len, value, Ghost(self.cap as int), Tracked(self.block.borrow_mut())) };\n            self.len += 1;",
     "self.len += 1;\n            unsafe { write(self.data, self.len - 1, value, Ghost(self.cap as int), Tracked(self.block.borrow_mut())) };"),
    ("velc-base", "buffer.rs", "extend", "self.reserve(self.len.checked_add(values.len()).ok_or(SPACE)?)?;", "self.reserve(values.len())?;"),
    ("velc-base", "buffer.rs", "pop", "read(self.data, self.len - 1,", "read(self.data, self.len,"),
    ("velc-base", "buffer.rs", "truncate", "if len < self.len {", "if len > self.len {"),
    ("velc-base", "buffer.rs", "drop", "            self.len = 0;\n", ""),
    ("velc-base", "buffer.rs", "drop", "if self.cap != 0 {", "if self.len != 0 {"),
    ("regex", "buffer.rs", "between", "if start <= end =>", "if end <= start =>"),
    ("regex", "buffer.rs", "of", "all.get(start..end)", "all.get(0..end)"),
    ("regex", "buffer.rs", "push", "self.used = before + cost as usize;", "self.used = before;"),
    ("regex", "buffer.rs", "pop", "self.used -= cost as usize;", ""),
    # The block of a compiled expression and the regex_t that names it: what
    # regfree takes for granted is what regcomp leaves.
    ("velc-base", "heap.rs", "fresh", "obtain::<T>(size_of::<T>())", "obtain::<T>(align_of::<T>())"),
    ("velc-base", "heap.rs", "fresh", "if at.addr() == 0 { return (at, Tracked(None)); }", ""),
    ("regex", "object.rs", "new", "        ptr_mut_write(opaque, Tracked(&mut field), core::ptr::null_mut());\n", ""),
    ("regex", "object.rs", "count", "ptr_mut_write(self.count,", "ptr_mut_write(self.opaque as *mut usize,"),
    ("regex", "object.rs", "fill", "size_of::<T>() == 0 || align_of::<T>() > ALIGNMENT", "size_of::<T>() == 0"),
    ("regex", "object.rs", "fill", "if at.addr() == 0 {", "if at.addr() == 1 {"),
    ("regex", "object.rs", "fill", "        ptr_mut_write(at, Tracked(&mut cell), value);\n", ""),
    ("regex", "object.rs", "fill", "        ptr_mut_write(opaque, Tracked(&mut slot.opaque), at);\n", ""),
    ("regex", "object.rs", "fill", "(0, Tracked(slot))", "(SPACE, Tracked(slot))"),
    ("regex", "object.rs", "take", "        ptr_mut_write(opaque, Tracked(&mut field), core::ptr::null_mut());\n", ""),
    ("regex", "object.rs", "take", "if at.addr() == 0 {", "if at.addr() == 1 {"),
    ("regex", "object.rs", "free", "let at = self.at;", "let at = self.at.with_addr(0);"),
    ("regex", "object.rs", "free", "let _ = ptr_mut_read(at, Tracked(&mut value));",
     "let _ = ptr_mut_read(at, Tracked(&mut value)); let _ = ptr_mut_read(at, Tracked(&mut value));"),
    ("regex", "object.rs", "value", "ptr_ref(at,", "ptr_ref(at.with_addr(0),"),
    # The arrays of the caller.
    ("regex", "room.rs", "set", "if i >= self.n {", "if i > self.n {"),
    ("regex", "room.rs", "put", "at(data, i)", "at(data, 0)"),
    ("regex", "room.rs", "cut", "if n == 0 { return None; }", ""),
    ("regex", "room.rs", "cut", "take_result_len(text.len(), n)", "text.len()"),
    ("regex", "room.rs", "cut", "put(data, len, 0,", "put(data, n, 0,"),
    ("regex", "room.rs", "copy", "while i < text.len()\n", "while i <= text.len()\n"),
    ("regex", "room.rs", "copy", "text[i], Ghost(n)", "text[0], Ghost(n)"),
    ("regex", "capture.rs", "publish", "out.set(i,s);", "out.set(0,s);"),
    ("regex", "capture.rs", "publish", "Room::new(p,n)", "Room::new(p,j)"),
    ("regex", "capture.rs", "publish", "        if !checked(slot(cap,j),t,utf){return None;}\n", ""),
    # The subject is not read behind its end, and a name keeps its terminator.
    ("regex", "chars.rs", "byte", "while self.known <= i && !self.ended", "while self.known <= i"),
    ("regex", "chars.rs", "byte", "if self.known == i && next != 0 {", "if self.known == i {"),
    ("regex", "chars.rs", "byte", "if next == 0 {", "if next == 1 {"),
    ("regex", "chars.rs", "load", "self.base.addr() + i", "self.base.addr() + i + 1"),
    ("regex", "chars.rs", "class_named", "i < CLASS_NAME_MAX &&", "i <= CLASS_NAME_MAX &&"),
    ("regex", "chars.rs", "class_named", " && i < name.len()", ""),
    ("timezone", "standalone.rs", "rule_local", "low32(days*86400)", "low32(days)"),
    ("timezone", "standalone.rs", "rule_local", "jan+offset+if l && m>2 {1}else{0}", "jan+offset"),
    ("timezone", "standalone.rs", "target_month_day", "low32(w-first)", "w-first"),
    ("timezone", "standalone.rs", "target_month_day", "low32(lead+7*(n-1))", "lead+7*(n-1)"),
    ("timezone", "standalone.rs", "summer_east", "low32(-west)", "-west"),
    ("timezone", "standalone.rs", "rule_year", "low32(y-1900)", "(y-1900)"),
    # The zone is left alone when the date does not fit.
    ("timezone", "standalone.rs", "answer", "out.isdst=", "if !dated {return Err(75);}\n    out.isdst="),
    ("timezone", "standalone.rs", "answer", "out.gmtoff=MaybeUninit::new(now.east);", ""),
    ("timezone", "standalone.rs", "year_of", "month_start(y)*86400>t\n", "month_start(y)*86400>t+1\n"),
    ("timezone", "standalone.rs", "year_of", "month_start(y+1)*86400<=t", "month_start(y+1)*86400<t"),
    ("velc-math", "float32.rs", "log_usual", " && x!=0x3f800000", ""),
    ("velc-math", "float32.rs", "exp_usual", "<0x42b00000", "<=0x42b00000"),
    ("velc-math", "exp.rs", "exp2_usual", "<0x03f0_0000_0000_0000", "<0x0400_0000_0000_0001"),
    ("velc-thread", "keys.rs", "find_free", "if !live[i] { return Some(i); }\n        i += 1;\n    }\n    None", "if live[i] { return Some(i); }\n        i += 1;\n    }\n    None"),
    ("velc-thread", "keys.rs", "key_index", "k < 128 { Some", "k <= 128 { Some"),
    ("velc-thread", "keys.rs", "make", "table.next = i;", "table.next = i + 1;"),
    ("velc-thread", "keys.rs", "retire", "forget(i);", "forget(i + 1);"),
    ("velc-thread", "keys.rs", "look", "place(i).value()", "place(i + 1).value()"),
    ("velc-thread", "keys.rs", "keep", "place(i).set_value", "place(i + 1).set_value"),
    ("velc-thread", "keys.rs", "take", "    requires i < 128,\n", "    requires i <= 128,\n"),
    ("dl", "standalone.rs", "bytes", "if 0<=length && length<i32::MAX {", "if 0<=length && length<=i32::MAX {"),
    ("velc-base", "clock.rs", "nanos_from_micros", "us && us < 1_000_000", "us && us <= 1_000_000"),
    ("velc-base", "clock.rs", "nanos_from_micros", "Some(us * 1000)", "Some(us * 1024)"),
    ("velc-base", "vdso.rs", "get", "image.size - at < n", "image.size - at + 1 < n"),
    ("velc-base", "vdso.rs", "get", "at > image.size - n", "at.saturating_sub(1) > image.size - n"),
    ("velc-base", "vdso.rs", "get", "at > image.size - n", "at >= image.size - n"),
    ("velc-base", "vdso.rs", "same", "image.size - at <= text.len()", "image.size - at < text.len()"),
    ("velc-base", "vdso.rs", "find", "offset != 0 || size > usize::MAX - base", "offset != 0"),
    ("posix", "checks.rs", "rename_plan", "if flags==0{264}", "if flags!=0{264}"),
    ("posix", "checks.rs", "rename_plan", "newfd as usize,new,flags as usize)", "newfd as usize,old,flags as usize)"),
    # The entry must pass the actual bound, lookup mode and operands to the scanner.
    ("core", STRING + "compatibility.rs", "strxfrm", "place_known(d, s, 0, len,", "place_known(d, s, 1, len,"),
    ("core", STRING + "compatibility.rs", "strxfrm", "copy_prefix(d, s, len + 1,", "copy_prefix(d, s, len,"),
    ("core", STRING + "compatibility.rs", "strxfrm_l", "strxfrm(d, s, n, Tracked(md), Tracked(ms), Ghost(src))", "strxfrm(d, s, n, Tracked(md), Tracked(ms), Ghost(src)) ^ 1"),
    ("core", STRING + "wide.rs", "wcsxfrm", "transform(d,s,cap,Tracked(md),Tracked(ma),Ghost(a))", "transform(d,s,cap,Tracked(md),Tracked(ma),Ghost(a)) ^ 1"),
    ("core", STRING + "wide.rs", "wcsxfrm_l", "transform(d,s,cap,Tracked(md),Tracked(ma),Ghost(a))", "transform(d,s,cap,Tracked(md),Tracked(ma),Ghost(a)) ^ 1"),
    ("core", STRING + "wide.rs", "transform", "write(d,payload,0,Tracked(&mut *dest))", "write(d,payload,1,Tracked(&mut *dest))"),
    ("core", STRING + "wide.rs", "transform", "write(d,payload,0,Tracked(&mut *dest));", "write(d,payload,0,Tracked(&mut *dest));\n        if len + 1 < cap { write(d,len+1,0,Tracked(&mut *dest)); }"),
    ("core", STRING + "width.rs", "span", "            return -1;", "            return narrowing(total);"),
    ("core", STRING + "width.rs", "wcswidth", "columns(p, n, Tracked(ma.tracked_unwrap()), Ghost(a))", "columns(p, n, Tracked(ma.tracked_unwrap()), Ghost(a)) ^ 1"),
    ("core", STRING + "width.rs", "wcswidth", "if n == 0 { return 0; }", "if n == 0 { return 1; }"),
    ("core", STRING + "lib.rs", "strcpy", "\n    d\n", "\n    s as *mut c_char\n"),
    ("core", STRING + "lib.rs", "stpcpy", "byte_position(d as *mut u8, end)", "byte_position(d as *mut u8, 0)"),
    ("core", STRING + "lib.rs", "strlen", "usize::MAX, Tracked(m)", "0, Tracked(m)"),
    ("core", STRING + "verified_scan.rs", "find_first", "if b == c || (use_end && b == 0)", "if b == 0"),
    ("core", STRING + "lib.rs", "strnlen", "n, Tracked(m)", "usize::MAX, Tracked(m)"),
    ("core", STRING + "lib.rs", "strchr", "find(s, c, false", "find(s, c, true"),
    ("core", STRING + "lib.rs", "strchrnul", "find(s, c, true", "find(s, c, false"),
    ("core", STRING + "lib.rs", "strrchr", "s as *const u8, c as u8, Tracked(m)", "s as *const u8, 0, Tracked(m)"),
    ("core", STRING + "compatibility.rs", "rindex", "strrchr(s, c, Tracked(m)", "strrchr(s, 0, Tracked(m)"),
    ("core", MEM + "extra.rs", "memchr", "searching(&span, x, false)", "searching(&span, x, true)"),
    ("core", MEM + "extra.rs", "byte_position", "p.with_addr(", "core::ptr::null_mut::<c_void>().with_addr("),
    ("core", MEM + "extra.rs", "copy_through", "transfer_prefix(dst, src, count,",
     "transfer_prefix(dst, src, count.saturating_sub(1),"),
    # memccpy may not touch either array behind the byte that it looks for.
    ("core", MEM + "extra.rs", "copy_through", "transfer_prefix(dst, src, count,", "transfer_prefix(dst, src, n,"),
    # One right to all the memory of a call: a store changes what a later load gives, and
    # nothing is loaded or stored that the caller did not promise.
    ("core", MEM + "compare.rs", None, "/// The first of w bytes that differs, or w.\nspec", """unsafe fn stale(c: &mut Span) -> (r: u8)
    requires old(c).copies(), old(c).compares(), old(c).n == 1
    ensures r == (old(c).image())(old(c).d()).bits
{
    unsafe { super::transfer::move_bytes(c); observed(&*c, 0, true) }
}
/// The first of w bytes that differs, or w.
spec"""),
    ("core", MEM + "compare.rs", None, "/// The first of w bytes that differs, or w.\nspec", """unsafe fn stale(c: &mut Span) -> (r: u8)
    requires old(c).copies(), old(c).compares(), old(c).n == 1
    ensures r == (old(c).image())(old(c).d()).bits
{
    unsafe { super::fill::set_bytes(c, 7); observed(&*c, 0, true) }
}
/// The first of w bytes that differs, or w.
spec"""),
    ("core", MEM + "compare.rs", None, "/// The first of w bytes that differs, or w.\nspec", """unsafe fn unpromised(c: &Span) -> (r: u8)
    requires c.n == 1
{
    unsafe { observed(c, 0, false) }
}
/// The first of w bytes that differs, or w.
spec"""),
    ("core", MEM + "fill.rs", None, "/// Smallest fill that goes", """unsafe fn unpromised(c: &mut Span)
    requires old(c).n == 1, old(c).reads(old(c).d())
{
    unsafe { pair(c, 0, 1, 1, 0) }
}
/// Smallest fill that goes"""),
    ("core", MEM + "transfer.rs", "move_bytes", "n >= BULK && (d >= s || s - d >= n)", "n >= BULK && (d >= s || s - d >= 1)"),
    ("core", MEM + "compare.rs", "block2", "x.trailing_zeros() / 8", "x.trailing_zeros() / 4"),
    ("core", MEM + "compare.rs", "block4", "x.trailing_zeros() / 8", "x.leading_zeros() / 8"),
    ("core", MEM + "compare.rs", "block8", "x.trailing_zeros() / 8", "x.trailing_zeros() / 16"),
    ("core", MEM + "lib.rs", "moving", "c.dst as *mut c_void", "c.src as *mut c_void"),
    ("core", MEM + "compare.rs", "decoded", "bits.trailing_zeros()", "bits.leading_zeros()"),
    ("core", STRING + "verified_copy.rs", None, "/// Native padding of a checked nonempty window (V4).",
     """unsafe fn stale(p: *mut u8, Tracked(m): Tracked<&mut Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (b: u8)
    requires old(m).shows(p as *const u8, v), v.len() == 1
    ensures b == v[0]
{
    unsafe { put(p, 0, 1, Tracked(&mut *m)); observe(p as *const u8, 0, Tracked(&*m), Ghost(v)) }
}
/// Native padding of a checked nonempty window (V4)."""),
    ("core", STRING + "verified_copy.rs", "place_known", "put(dr, take, 0,", "put(d, take, 0,"),
    ("core", STRING + "verified_copy.rs", "cat_fit", "let len = dlen + end;", "let len = end;"),
    ("core", STRING + "verified_copy.rs", "cat_fit", "let len = dlen + slen;", "let len = size + slen;"),
    ("core", STRING + "verified_copy.rs", "quiet_end", "skip_quiet::<false>(s, from, n, 0,", "skip_quiet::<false>(s, from, usize::MAX, 0,"),
    ("core", STRING + "verified_copy.rs", "cat_fit", "if end < cap {", "if end <= cap {"),
    ("core", STRING + "verified_copy.rs", "copy", "put_zeros(d, i + 1, n,", "put_zeros(d, i + 1, n - 1,"),
    ("core", STRING + "verified_copy.rs", "token_slot", "store(raw_slot, 0, p.next.ptr,", "store(raw_slot, 0, p.token.ptr,"),
    ("core", STRING + "verified_copy.rs", "copy_return", "byte_position(d, end)", "byte_position(d, end + 1)"),
    ("core", STRING + "verified_scan.rs", "record", "let word = self.words[i] | (1u64 << shift);",
     "let word = 1u64 << shift;"),
    ("core", STRING + "verified_scan.rs", "test", "(byte >> 6) as usize", "(byte >> 7) as usize"),
    ("core", STRING + "lib.rs", "strcspn", "scan_reject(s as *const u8, reject as *const u8,",
     "scan_set(s as *const u8, reject as *const u8, true,"),
    ("core", STRING + "lib.rs", "strpbrk", "hit.ptr as *mut c_char\n}", "s as *mut c_char\n}"),
    ("core", STRING + "extended.rs", "memmem", "false, true, Tracked(mh)", "false, false, Tracked(mh)"),
    ("core", STRING + "extended.rs", "strstr", "false, false, Tracked(mh)", "true, false, Tracked(mh)"),
    ("core", STRING + "extended.rs", "strcasestr", "true, false, Tracked(mh)", "false, false, Tracked(mh)"),
    ("core", STRING + "verified_find.rs", "observe", "byte_at(s, i,", "byte_at(s, 0,"),
    ("stdio", "stdio_ext.rs", "__freadptr", "ptr_mut_write(out_size, Tracked(slot.tracked_borrow_mut()), n)",
     "ptr_mut_write(out_size, Tracked(slot.tracked_borrow_mut()), n ^ 1)"),
    ("stdio", "stdio_ext.rs", "__freadptr", "returned as *const u8", "returned.with_addr(0) as *const u8"),
    ("stdio", "stdio_ext.rs", "__freadptrinc", "skip_borrowed_window(f, n);", "skip_borrowed_window(f, 0);"),
    ("stdio", "stdio_ext.rs", "__fseterr", "f | ERROR_BIT", "f & !ERROR_BIT"),
    ("stdio", "stdio_ext.rs", "purge_borrowed_windows", "    f.stop_writing();\n", ""),
    *(("core", STRING + "extended.rs", entry, "\n    p as *mut c_char\n}", "\n    p.with_addr(1) as *mut c_char\n}")
      for entry in ("strsep", "strtok_r")),
    ("core", STRING + "verified_copy.rs", "mark_token", "put(buf, end, 0,", "put(buf, end, 1,"),
    ("core", STRING + "verified_find.rs", "first_start", "        r\n    }", "        r+1\n    }"),
    ("core", STRING + "verified_find.rs", "short_length", "while i<=4", "while i<=3"),
    ("core", STRING + "verified_find.rs", "find", "if short<=4 { short }", "if short<=5 { short }"),
    ("core", STRING + "verified_find.rs", "find", "skip_quiet::<false>(needle,0,usize::MAX,0", "skip_quiet::<true>(needle,0,usize::MAX,1"),
    ("core", STRING + "verified_find.rs", "find", "super::strlen(needle as", "super::strlen(hay as"),
    ("core", STRING + "verified_find.rs", "fold_critical", "critical(s,m,true,rev,", "critical(s,m,true,false,"),
    ("core", STRING + "verified_find.rs", "agree", "        t+=1;", "        t+=2;"),
    ("core", STRING + "verified_find.rs", "far_step", "if best>other { best }", "if best<other { best }"),
    ("core", STRING + "verified_find.rs", "short_string", "value:Some(start)", "value:None"),
    ("core", STRING + "verified_find.rs", "short_string", "if x&mask==y&mask", "if x&mask!=y&mask"),
    ("core", STRING + "verified_find.rs", "long_string", "matches(hay,needle,0,m,false,false", "matches(hay,needle,0,m,true,false"),
    ("core", STRING + "verified_find.rs", "critical",
     "        let a=unsafe { symbol(s,k+r,fold,rev,Tracked(mn), Ghost(raw)) };",
     "        let _extra_a=unsafe { symbol(s,k+r,fold,rev,Tracked(mn), Ghost(raw)) };\n"
     "        let _extra_b=unsafe { symbol(s,j+r,fold,rev,Tracked(mn), Ghost(raw)) };\n"
     "        proof { pairs = pairs+1; }\n"
     "        let a=unsafe { symbol(s,k+r,fold,rev,Tracked(mn), Ghost(raw)) };"),
    # The right to an array: what was known before a store is not true after it, and
    # neither a null pointer nor an index behind the end can be used. Verus refuses a
    # verified function that makes a right as unsupported code.
    ("core", EXTENT, None, PUT, """fn stale(p: *mut u8, Tracked(m): Tracked<&mut Extent<u8>>, Ghost(v): Ghost<Seq<u8>>)
    requires old(m).shows(p as *const u8, v), v.len() == 1
{
    store(p, 0, 1, Tracked(&mut *m));
    let _ = load(p as *const u8, 0, Tracked(&*m), Ghost(v));
}
""" + PUT),
    ("core", EXTENT, None, PUT, """fn null(p: *const u8, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>)
    requires v.len() == 1, p@.addr == 0
{
    let _ = load(p, 0, Tracked(m), Ghost(v));
}
""" + PUT),
    ("core", EXTENT, None, PUT, """fn beyond(p: *mut u8, i: usize, Tracked(m): Tracked<&mut Extent<u8>>)
    requires old(m).start() == p, i <= old(m).image().len()
{
    store(p, i, 1, Tracked(&mut *m));
}
""" + PUT),
    ("core", STRING + "wide.rs", "copying", "write(d,i,0,", "write(d,i,1,"),
    ("core", STRING + "wide.rs", "transform", "copy_prefix(d,s,payload,", "copy_prefix(d,s,payload.saturating_sub(1),"),
    ("core", STRING + "wide.rs", "transform", "write(d,payload,0,", "write(d,cap,0,"),
    ("core", STRING + "wide_ops.rs", "materialize", "put(p,search.end,0,", "put(p,search.start,0,"),
    ("core", STRING + "wide.rs", "ptr", "(i as u128)*4u128", "(i as u128)*2u128"),
    *POST_ONLY,
    ("core", STRING + "wide.rs", "wcsncmp", "compare(s,t,n,1", "compare(s,t,n.saturating_add(1),1"),
    ("core", STRING + "wide.rs", "cmp", "i+=step;", "i+=step+1;"),
    ("core", STRING + "wide.rs", "wcschr", "find::<false>(s,c,Tracked(ma)", "find::<true>(s,c,Tracked(ma)"),
    ("core", STRING + "wide.rs", "forward", "if c==key{return Some(at+k);}", "if c==key{return None;}"),
    ("core", STRING + "wide.rs", "forward", "at+=k;", "at+=k+1;"),
    ("core", STRING + "wide.rs", "cmp", "if x!=y||x==0", "if x!=y"),
    ("core", STRING + "wide.rs", "substring", "search::<false>(p,key,Tracked(ma)", "search::<true>(p,key,Tracked(ma)"),
    ("core", STRING + "wide.rs", "substring", "in_source(p,i,Tracked(ma)", "in_source(p,i+1,Tracked(ma)"),
    ("core", STRING + "wide.rs", "first_short", "if word==head {", "if word==head && j!=1 {"),
    ("core", STRING + "wide.rs", "debit", "Some(available-cost)", "Some(available)"),
    ("core", SORT + "lib.rs", "limited_insert", "if left==0 { return (m,0,false,", "if left==0 { return (m,0,true,"),
    ("core", SORT + "lib.rs", "find", "let m=lo+(hi-lo)/2;", "let m=lo;"),
    # A swap that moves nothing, only a part, or one element twice.
    ("core", SORT + "lib.rs", "exchange", "exchange_bytes(s,a,b,", "exchange_bytes(s,a,a,"),
    ("core", SORT + "lib.rs", "exchange_bytes", "        swap_bytes::<32>(&w,i,Tracked(&mut x),Tracked(&mut y));\n", ""),
    ("core", SORT + "lib.rs", "exchange_bytes", "if w.width-i==1 {", "if w.width-i==2 {"),
    ("core", SORT + "lib.rs", "windows", "record_at(s.base,b,s.n,s.size)", "record_at(s.base,a,s.n,s.size)"),
    # A comparison of other elements than the proof says.
    ("core", SORT + "lib.rs", "compare", "raw_compare(s,ap,bp,", "raw_compare(s,bp,ap,"),
    ("core", SORT + "lib.rs", "search_compare", "record_at(s.base,i,s.n,s.size)", "record_at(s.base,0,s.n,s.size)"),
    ("core", SORT + "lib.rs", "search_pointer", "Some(i)=>record_at(s.base,i,", "Some(_i)=>record_at(s.base,0,"),
    # An order that nobody promised, and an array that is smaller than its elements.
    ("core", SORT + "lib.rs", "compare", "    ensures r<=0 ==>", "    ensures s.answers@.ordered(), r<=0 ==>"),
    ("core", SORT + "lib.rs", "sort_array", "sort_cells(base,n,size,cmp,ctx,cells,answers)",
     "sort_cells(base,n,size.saturating_add(1),cmp,ctx,cells,answers)"),
    ("velc-bytes", "scans.rs", "clear_tail", "fill_byte(c,i,0);", "fill_byte(c,i,1);"),
    # A store outside the string or to another character, and a store that nobody notices.
    ("velc-bytes", "scans.rs", "fill_byte", "requires j<old(c).limit, old(c).valid(),", "requires old(c).valid(),"),
    ("velc-bytes", "scans.rs", "fill_byte", "put(c.base,j,v,", "put(c.base,0,v,"),
    ("velc-bytes", "scans.rs", "read", "look(p,j,", "look(p,0,"),
    ("core", PATH + "lib.rs", "basename", "    requires s@.addr<usize::MAX,\n", ""),
    ("core", PATH + "lib.rs", "dirname", "    requires s@.addr<usize::MAX,\n", ""),
    ("core", PATH + "lib.rs", "base_nonempty", "PathResult{p:result,image:view.image,", "PathResult{p:result,image:Ghost(scans::present(a)),"),
    ("core", "velc-integer/src/lib.rs", "swap_pairs", "put(dst,i,b,", "put(dst,i,a,"),
    ("core", "velc-integer/src/lib.rs", "swap_pairs", "put(dst,i+1,a,", "put(dst,i+2,a,"),
    ("core", "velc-integer/src/lib.rs", "swap_pairs", "while n-i>=2", "while n-i>=1"),
    ("core", PATH + "lib.rs", "dir_nonempty",
     "return PathResult{p:literal(false),", "return PathResult{p:literal(true),"),
    ("velc-bytes", "dup.rs", "write_duplicate", "fill_byte(&mut view,n,0);", "fill_byte(&mut view,n,1);"),
    ("velc-bytes", "dup.rs", "duplicate", "allocate(n+1)", "allocate(n)"),
    ("velc-bytes", "dup.rs", "strdup", "    requires 0<p@.addr<usize::MAX,\n", ""),
    ("velc-bytes", "dup.rs", "strndup", "requires n==0 || 0<p@.addr<usize::MAX,", "requires true,"),
    # Strings of a C caller: read past the end, ended too early, or without a bound.
    ("velc-bytes", "dup.rs", "strdup", "requires 0<p@.addr<usize::MAX,", "requires p@.addr!=0,"),
    # A string at the last address: its first byte would end behind the address space.
    ("velc-base", "caller.rs", None, "", """fn last_prefix(at: *const u8)
    requires at@.addr == usize::MAX,
{
    proof { layouts(); }
    let _ = unsafe { prefix(at, 1) };
}"""),
    ("velc-base", "caller.rs", None, "", """fn last_own_string(at: *mut u8)
    requires at@.addr == usize::MAX,
{
    proof { layouts(); }
    let _ = unsafe { own_string(at) };
}"""),
    ("velc-base", "caller.rs", None, "", """fn last_string(at: *const u8)
    requires at@.addr == usize::MAX,
{
    proof { layouts(); }
    let _ = unsafe { string(at) };
}"""),
    # Callers that break one clause of what a trusted function asks for, and only this one.
    ("velc-base", "caller.rs", None, "", """fn array_of_another_length<const N: usize>(room: Room<'_, u8>)
    requires N > 0, forall|i: int| 0 <= i < N ==> (#[trigger] room.all()[i]).is_init(),
{
    let _ = room.array::<N>();
}"""),
    ("velc-base", "caller.rs", None, "", """fn array_without_elements<const N: usize>(room: Room<'_, u8>)
    requires room.all().len() == N, forall|i: int| 0 <= i < N ==> (#[trigger] room.all()[i]).is_init(),
{
    let _ = room.array::<N>();
}"""),
    ("velc-base", "caller.rs", None, "", """fn array_without_values<const N: usize>(room: Room<'_, u8>)
    requires room.all().len() == N, N > 0,
{
    let _ = room.array::<N>();
}"""),
    ("velc-base", "caller.rs", None, "", """fn copy_past_the_end(from: &[u8], to: *mut u8, k: usize, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&mut Cells<u8>>)
    requires k + from.len() <= n + 1, holds(*old(cells), to, n),
{
    copy(from, to, k, Ghost(n), Tracked(cells));
}"""),
    ("velc-base", "caller.rs", None, "", """fn copy_elsewhere(from: &[u8], to: *mut u8, k: usize, Ghost(n): Ghost<int>, Tracked(cells): Tracked<&mut Cells<u8>>)
    requires k + from.len() <= n,
{
    copy(from, to, k, Ghost(n), Tracked(cells));
}"""),
    ("velc-base", "caller.rs", None, "", """fn lend_nowhere<T>(data: *mut T, n: usize)
{
    let _ = unsafe { lend(data, n) };
}"""),
    ("velc-base", "caller.rs", None, "", """fn lend_valued_nowhere<T>(data: *mut T, n: usize)
{
    let _ = unsafe { lend_valued(data, n) };
}"""),
    ("velc-base", "caller.rs", None, "", """fn show_nowhere<T>(data: *const T, n: usize)
{
    let _ = unsafe { show(data, n) };
}"""),
    ("velc-base", "caller.rs", None, "", """fn first_and_the_end(text: &Text<'_, u8>, k: usize)
    requires k <= text.rest().len() + 1,
{
    let _ = text.first(k);
}"""),
    ("velc-base", "caller.rs", None, "", """fn slice_too_long(at: *const u8, n: usize, Tracked(cells): Tracked<&Cells<u8>>)
    requires n <= isize::MAX + 1, aligned(at as *mut u8), holds(*cells, at as *mut u8, n as int), valued(*cells, n as int),
{
    let _ = slice_of(at, n, Tracked(cells));
}"""),
    ("velc-base", "caller.rs", None, "", """fn slice_at_null(at: *const u8, n: usize, Tracked(cells): Tracked<&Cells<u8>>)
    requires n <= isize::MAX, holds(*cells, at as *mut u8, n as int), valued(*cells, n as int),
{
    let _ = slice_of(at, n, Tracked(cells));
}"""),
    ("velc-base", "caller.rs", None, "", """fn slice_elsewhere(at: *const u8, n: usize, Tracked(cells): Tracked<&Cells<u8>>)
    requires n <= isize::MAX, aligned(at as *mut u8), valued(*cells, n as int),
{
    let _ = slice_of(at, n, Tracked(cells));
}"""),
    ("velc-base", "caller.rs", None, "", """fn slice_without_values(at: *const u8, n: usize, Tracked(cells): Tracked<&Cells<u8>>)
    requires n <= isize::MAX, aligned(at as *mut u8), holds(*cells, at as *mut u8, n as int),
{
    let _ = slice_of(at, n, Tracked(cells));
}"""),
    ("velc-base", "caller.rs", None, "", """fn filled_without_bytes(data: *mut u8, n: usize)
    requires n <= isize::MAX, lendable(data, n as int),
{
    let _ = unsafe { filled(data, n) };
}"""),
    ("velc-base", "caller.rs", None, "", """fn filled_too_long(data: *mut u8, n: usize)
    requires 0 < n <= isize::MAX + 1, lendable(data, n as int),
{
    let _ = unsafe { filled(data, n) };
}"""),
    ("velc-base", "caller.rs", None, "", """fn filled_nowhere(data: *mut u8, n: usize)
    requires 0 < n <= isize::MAX,
{
    let _ = unsafe { filled(data, n) };
}"""),
    ("velc-base", "heap.rs", None, "", """fn resize_of_a_stranger<T>(from: *mut T, size: usize, Ghost(cap): Ghost<int>, Tracked(block): Tracked<&mut Block<T>>)
    requires cap == 0 ==> from@.addr == 0, 0 < width::<T>(), grain::<T>() <= ALIGNMENT, 0 < size, cap * width::<T>() <= size,
{
    let _ = unsafe { resize(from, size, Ghost(cap), Tracked(block)) };
}"""),
    ("velc-base", "heap.rs", None, "", """fn resize_of_no_block<T>(from: *mut T, size: usize, Ghost(cap): Ghost<int>, Tracked(block): Tracked<&mut Block<T>>)
    requires old(block).owns(from, cap), 0 < width::<T>(), grain::<T>() <= ALIGNMENT, 0 < size, cap * width::<T>() <= size,
{
    let _ = unsafe { resize(from, size, Ghost(cap), Tracked(block)) };
}"""),
    ("velc-base", "heap.rs", None, "", """fn resize_without_width<T>(from: *mut T, size: usize, Ghost(cap): Ghost<int>, Tracked(block): Tracked<&mut Block<T>>)
    requires old(block).owns(from, cap), cap == 0 ==> from@.addr == 0, grain::<T>() <= ALIGNMENT, 0 < size, cap * width::<T>() <= size,
{
    let _ = unsafe { resize(from, size, Ghost(cap), Tracked(block)) };
}"""),
    ("velc-base", "heap.rs", None, "", """fn resize_for_more_alignment<T>(from: *mut T, size: usize, Ghost(cap): Ghost<int>, Tracked(block): Tracked<&mut Block<T>>)
    requires old(block).owns(from, cap), cap == 0 ==> from@.addr == 0, 0 < width::<T>(), grain::<T>() <= ALIGNMENT + 1, 0 < size, cap * width::<T>() <= size,
{
    let _ = unsafe { resize(from, size, Ghost(cap), Tracked(block)) };
}"""),
    ("velc-base", "heap.rs", None, "", """fn resize_to_nothing<T>(from: *mut T, size: usize, Ghost(cap): Ghost<int>, Tracked(block): Tracked<&mut Block<T>>)
    requires old(block).owns(from, cap), cap == 0 ==> from@.addr == 0, 0 < width::<T>(), grain::<T>() <= ALIGNMENT, cap * width::<T>() <= size,
{
    let _ = unsafe { resize(from, size, Ghost(cap), Tracked(block)) };
}"""),
    ("velc-base", "heap.rs", None, "", """fn resize_that_cuts<T>(from: *mut T, size: usize, Ghost(cap): Ghost<int>, Tracked(block): Tracked<&mut Block<T>>)
    requires old(block).owns(from, cap), cap == 0 ==> from@.addr == 0, 0 < width::<T>(), grain::<T>() <= ALIGNMENT, 0 < size, cap * width::<T>() <= size + 1,
{
    let _ = unsafe { resize(from, size, Ghost(cap), Tracked(block)) };
}"""),
    ("velc-base", "heap.rs", None, "", """fn obtain_nothing<T>()
{
    let _ = obtain::<T>(0);
}"""),
    ("velc-base", "heap.rs", None, "", """fn release_of_another_block<T>(data: *mut T, Ghost(size): Ghost<int>, Tracked(bytes): Tracked<PointsToRaw>, Tracked(right): Tracked<Dealloc>)
    requires bytes.is_range(data@.addr as int, size), bytes.provenance() == data@.provenance,
{
    unsafe { release(data, Ghost(size), Tracked(bytes), Tracked(right)) }
}"""),
    ("velc-base", "heap.rs", None, "", """fn release_of_some_bytes<T>(data: *mut T, Ghost(size): Ghost<int>, Tracked(bytes): Tracked<PointsToRaw>, Tracked(right): Tracked<Dealloc>)
    requires frees(right, data, size), bytes.provenance() == data@.provenance,
{
    unsafe { release(data, Ghost(size), Tracked(bytes), Tracked(right)) }
}"""),
    ("velc-base", "heap.rs", None, "", """fn release_of_other_memory<T>(data: *mut T, Ghost(size): Ghost<int>, Tracked(bytes): Tracked<PointsToRaw>, Tracked(right): Tracked<Dealloc>)
    requires frees(right, data, size), bytes.is_range(data@.addr as int, size),
{
    unsafe { release(data, Ghost(size), Tracked(bytes), Tracked(right)) }
}"""),
    # Bodies that break one clause of a contract that no proof needs, and only this one.
    ("velc-base", "block.rs", "grown", "if need > limit {", "if need >= limit {"),
    ("velc-base", "block.rs", "grown", "{ cap * 2 }", "{ if cap == 0 { 0 } else { cap * 2 - 1 } }"),
    ("velc-base", "buffer.rs", "extend", "        self.reserve(self.len.checked_add(values.len()).ok_or(SPACE)?)?;", "        if values.len() > 0 { return Ok(()); }\n        self.reserve(self.len.checked_add(values.len()).ok_or(SPACE)?)?;"),
    ("velc-base", "buffer.rs", "extend", "ok_or(SPACE)", "ok_or(1)"),
    ("velc-base", "buffer.rs", "filled", "        Ok(buf)\n", "        Ok(Self::new())\n"),
    ("velc-base", "buffer.rs", "filled", "buf.reserve(len)?;", "if buf.reserve(len).is_err() { return Err(1); }"),
    ("velc-base", "buffer.rs", "extend", "        self.reserve(self.len.checked_add(values.len()).ok_or(SPACE)?)?;", "        let Some(need) = self.len.checked_add(values.len()) else { self.truncate(0); return Err(SPACE); };\n        self.reserve(need)?;"),
    ("velc-base", "caller.rs", "extent", "{ n } else", "{ 0 } else"),
    ("velc-base", "caller.rs", "measured", "    text.slice()\n", "    &[0u8]\n"),
    ("velc-base", "caller.rs", "limited", "    slice_of(at, r, cells)\n", "    if most > 0 { &[0u8] } else { &[] }\n"),
    ("velc-base", "gate.rs", "error", "(usize::MAX - raw + 1) as i32", "1"),
    ("velc-base", "gate.rs", "word", "{ v as usize }", "{ 0 }"),
    ("velc-base", "gate.rs", "word", "usize::MAX - ((-1i64 - v as i64) as usize)", "0"),
    ("velc-base", "heap.rs", None, "", """fn array_too_large<T>(n: usize)
    requires 0 < width::<T>(), grain::<T>() <= ALIGNMENT, 0 < n, n * width::<T>() <= isize::MAX + 1,
{
    let _ = array::<T>(n);
}"""),
    ("velc-base", "caller.rs", "extent", "if n <= isize::MAX as usize / 8 { n }", "if true { n }"),
    ("velc-base", "caller.rs", "length", "while i < most &&", "while"),
    ("velc-base", "caller.rs", "length", "        i += 1;\n", "        i += 2;\n"),
    ("velc-base", "caller.rs", "limited", "slice_of(at, r, cells)", "slice_of(at, r + 1, cells)"),
    ("velc-base", "caller.rs", "string", "prefix(at, usize::MAX)", "prefix(at, 4096)"),
    ("velc-base", "caller.rs", "ended", "first_end(*cells, 0, n + 1)", "n"),
    ("velc-base", "caller.rs", "look/1", "i * size_of::<T>()", "i"),
    ("velc-base", "caller.rs", "bytes/2", "requires n <= isize::MAX, lendable(data as *mut u8,", "requires lendable(data as *mut u8,"),
    ("velc-base", "caller.rs", "pointers/1", "requires self.start() % 8 == 0, self.all().len() % 8 == 0,", "requires self.all().len() % 8 == 0,"),
    ("velc-base", "caller.rs", "pointers/1", "let n = self.n / 8;", "let n = self.n / 4;"),
    ("stdio", "fmtmsg.rs", "token", 'if word(src,start,end,b"label")', 'if word(src,start,end,b"Label")'),
    ("stdio", "fmtmsg.rs", "route", "{ (mc & if console {512}", "{ (mc & if console {256}"),
    ("stdio", "fmtmsg.rs", "status", "{ if console_bad {if print_bad {-1i32}", "{ if console_bad {if print_bad {4i32}"),
    ("stdio", "output_bounds.rs", "raw_mode_flags", "b'x'=>MODE_EXCLUSIVE,_=>0", "b'x'=>0,_=>0"),
    ("stdio", "buffer_math.rs", "write_step", "if sent>=first && sent-first>=second {None}", "if sent>=first {None}"),
    ("velc-base", "environment.rs", "advance", "wrapping_add(n))", "wrapping_add(n ^ 1))"),
    # What is read belongs to the place where it is read.
    ("velc-base", "environment.rs", "compare", "read_byte(s,i,Tracked(entry))", "read_byte(key,i,Tracked(entry))"),
    ("velc-base", "environment.rs", "name_bytes", "read_byte(p,n,", "read_byte(p.with_addr(0),n,"),
    ("velc-base", "environment.rs", "search", "if base as usize==0 { return core::ptr::null_mut(); }", ""),
    ("velc-base", "environment.rs", "search", "record(base,i,", "record(base.with_addr(0),i,"),
    ("velc-base", "auxv.rs", "environment_words", "present(p,i,", "present(p.with_addr(0),i,"),
    ("velc-base", "auxv.rs", "startup", "read_pair(base,i,", "read_pair(base.with_addr(0),i,"),
    ("velc-base", "auxv.rs", "lookup", "if base as usize==0 || key==0 { return (0,2); }", "if key==0 { return (0,2); }"),
    ("rt", "startup_checks.rs", "phdr_kind", "3 => PhdrKind::Reject,", "3 => PhdrKind::Ignore,"),
    ("rt", "startup_checks.rs", "module_address", "offset>=size", "offset>size"),
    ("rt", "startup_checks.rs", "legacy_argv_offset", "let n=argc as usize+1;", "let n=argc as usize;"),
    ("rt", "startup_checks.rs", "builtin_tls_fits", "    envelope <= BUILTIN_TLS_BYTES\n", "    envelope <= BUILTIN_TLS_BYTES + 1\n"),
    ("rt", "startup_checks.rs", "record_mapping", "if permanent { (0, 0) }", "if permanent { (base, len) }"),
    ("rt", "exit_plan.rs", "quick_push", "if n<32", "if n<=32"),
    ("rt", "exit_plan.rs", "quick_push", "new_len:n+1", "new_len:n"),
    ("rt", "exit_plan.rs", "exit_requests", "(231, 60, status as usize)", "(60, 231, status as usize)"),
    ("rt", "exit_plan.rs", "exit_requests", "(231, 60, status as usize)", "(231, 60, status as u8 as usize)"),
    ("thread_meta", "standalone.rs", "schedule_request", "None=>(142,", "None=>(144,"),
    ("thread_meta", "standalone.rs", "set_affinity_plan", "{(203,n)}", "{(203,n as u32 as usize)}"),
    ("thread_unit", "standalone.rs", "reclaim_range", "tls - stack, len + stack", "tls, len + stack"),
    ("thread_unit", "standalone.rs", "reclaim_range", "len + stack, vm::wait", "len, vm::wait"),
    ("thread_unit", "standalone.rs", "owned_stack_base", "tls.wrapping_sub(stack.size)",
     "tls.wrapping_sub(stack.guard)"),
    ("thread_unit", "state.rs", "page", "if n>usize::MAX-(unit-1)", "if n>=usize::MAX-(unit-1)"),
    ("thread_unit", "state.rs", "plan", "if top<size || size-loss<STACK_MIN", "if top<=size || size-loss<STACK_MIN"),
    ("thread_unit", "state.rs", "plan", "if a>isize::MAX as usize || g>isize::MAX as usize-a",
     "if g==0 || a>isize::MAX as usize || g>isize::MAX as usize-a"),
    ("thread_unit", "state.rs", "cleanup_route", "unregister_error!=0 || !has_mapping(mapping_len)",
     "!has_mapping(mapping_len)"),
    ("thread_unit", "state.rs", "cleanup_route", "unregister_error!=0 || !has_mapping(mapping_len)",
     "unregister_error!=0"),
    ("thread_unit", "state.rs", "has_mapping", "{length!=0}", "{true}"),
    ("thread_unit", "cancel_lease.rs", "retire_entries", "while i < entries.len()", "while i < entries.len().saturating_sub(1)"),
    ("thread_unit", "cancel_modes.rs", "update", "let max = if is_type { 1 } else { 2 };", "let max = 1;"),
    ("thread_unit", "cancel_modes.rs", "update", "Some((old as i32,", "Some((old as i32 + 1,"),
    ("thread_unit", "cancel_modes.rs", "explicit_pending", "{ disable == 0 &&", "{ disable != 1 &&"),
    ("thread_unit", "cancel_modes.rs", "checkpoint_result", "if explicit_pending(disable,pending) {", "if pending != 0 {"),
    ("thread_unit", "cancel_modes.rs", "checkpoint_result", "Some(usize::MAX)", "Some(usize::MAX-1)"),
    ("thread_unit", "cancel_modes.rs", "post_word", "{ Some(1) }", "{ Some(2) }"),
    ("thread_unit", "cancel_modes.rs", "post_word", "else { None }", "else { Some(1) }"),
    ("velc-thread", "cancel.rs", "bypass", "{ mode==1 || (mode!=0 && close) }", "{ mode==1 }"),
    ("velc-thread", "cancel.rs", "interrupted", "{ result==usize::MAX-3 && !close", "{ result==usize::MAX-3 && close"),
    ("velc-thread", "cancel.rs", "terminates", "{ mode==0 || asynchronous!=0 }", "{ mode==0 && asynchronous!=0 }"),
    ("velc-thread", "cancel_state.rs", "start_fields", "{ (0,0,0) }", "{ (0,1,0) }"),
    ("velc-thread", "cancel_state.rs", "exit_fields", "{ (1,0) }", "{ (0,0) }"),
    ("wait", "pi.rs", "command", "else if take{134}", "else if take{6}"),
    ("wait", "pi.rs", "self_action", "else if kind==2{2}", "else if kind==2{3}"),
    ("wait", "robust.rs", "release_word", "{0x7fffffff}", "{0}"),
    ("wait", "robust.rs", "object_from_node", "Some(n-32)", "Some(n-31)"),
    ("execpath", "variadic.rs", "assemble", "*slot = *value;j+=1", "*slot = null;j+=1"),
    ("fsmeta", "checks.rs", "fd_exec_retry", "raw==usize::MAX-37", "raw==usize::MAX-36"),
    ("accounts", "standalone.rs", "shell_line_extent", "got as usize>=capacity", "got as usize>capacity"),
    ("velc-thread", "mask.rs", "group_target", "Some(-pgrp)", "Some(pgrp)"),
    ("cexp", "catan.rs", "atanh_rotate64", "(a,x)", "(a,y)"),
    # The bit-vector proof starts from the changed calculation; the result it
    # must establish is the same.
    ("cexp", "catan.rs", "atanh_leave32",
     "let r=yb|(a<<32);\n    assert(r&0xffff_ffffu64==yb && (r>>32)==(x^SIGN32) as u64) by(bit_vector)\n"
     "        requires r==yb|(a<<32),",
     "let r=yb|(a<<31);\n    assert(r&0xffff_ffffu64==yb && (r>>32)==(x^SIGN32) as u64) by(bit_vector)\n"
     "        requires r==yb|(a<<31),"),
    ("cexp", "csinh.rs", "rotate_sign", "let r=w^s;", "let r=w;"),
    ("velc-thread", "attributes.rs", "set_int_attr", "IntAttr::Policy=> a.policy=n,", "IntAttr::Policy=> {a.policy=n; a.priority=n;},"),
    ("velc-thread", "attributes.rs", "stack_default", "let j = off + 40;", "let j = off + 56;"),
    ("velc-thread", "attributes.rs", "stack_default", "if phdr_addr.checked_add(n).is_none()", "if phdr_addr.checked_add(n).is_some()"),
    ("velc-thread", "attributes.rs", "cached", "if p >= 0 {", "if p >= -1 {"),
    ("velc-thread", "attributes.rs", "encode_word", "pack(old,128,v<<7)", "pack(old,128,v<<6)"),
    ("velc-thread", "mask.rs", "queue_head", "action:-1,", "action:0,"),
    ("thread_meta", "standalone.rs", "pthread_getcpuclockid", "Tracked(p), thread_cpu_clock(tid)", "Tracked(p), thread_cpu_clock(tid) ^ 4"),
    ("thread_meta", "standalone.rs", "pthread_getcpuclockid", "target.addr() + 48", "target.addr() + 56"),
    ("thread_meta", "standalone.rs", "thread_cpu_clock", "let x=(-1i64-tid as i64)*8+6;", "let x=(-1i64-tid as i64)*8+2;"),
    ("thread_meta", "standalone.rs", "sched_number", "SchedCall::Yield=>24,", "SchedCall::Yield=>25,"),
    ("thread_meta", "standalone.rs", "count_byte", "\n    ((v>>0)&1)+", "\n    0u8+"),
    ("velc-alloc", "pool_logic.rs", "bank_index", "{x-count}", "{x-count+1}"),
    ("velc-alloc", "pool_logic.rs", "reset_idle", "if self.recycled!=self.issued {", "if self.recycled==self.issued {"),
    ("velc-alloc", "pool_logic.rs", "fork_coordinate", "Some((1,step-32))", "Some((1,step-31))"),
    ("velc-alloc", "plan.rs", "requested_alignment", "n>=limit-slack", "n>limit-slack"),
    # The pointers of the allocator: what a block is, where it is and who has it.
    ("velc-alloc", "allocator.rs", "allocate", "base.addr() + place.data)", "base.addr() + place.data + 8)"),
    ("velc-alloc", "allocator.rs", "allocate", "base.addr() + place.head)", "base.addr() + place.data)"),
    ("velc-alloc", "allocator.rs", "allocate", "mapped_len: len,", "mapped_len: size,"),
    ("velc-alloc", "allocator.rs", "allocate", "requested: size }", "requested: len }"),
    ("velc-alloc", "allocator.rs", "allocate", "mapping_len(size, align)", "mapping_len(size, 16)"),
    ("velc-alloc", "allocator.rs", "allocate", "if align == BASE_ALIGN &&", "if align >= BASE_ALIGN &&"),
    ("velc-alloc", "allocator.rs", "allocate", "obtain(len, reuse &&", "obtain(len, align == BASE_ALIGN ||"),
    ("velc-alloc", "allocator.rs", "allocate", "(needed, map(needed))", "(len, map(needed))"),
    ("velc-alloc", "allocator.rs", "obtain", "if reuse && !cfg!", "if !cfg!"),
    ("velc-alloc", "allocator.rs", "obtain", "RECYCLED[i][j % 8][j / 8].take()", "RECYCLED[0][j % 8][j / 8].take()"),
    ("velc-alloc", "allocator.rs", "obtain", "DIRECT_PAGE_CACHE[0].take()", "RECYCLED[0][0][0].take()"),
    ("velc-alloc", "pool_logic.rs", "recycle_depth", "3=>32", "3=>33"),
    ("velc-alloc", "pool_logic.rs", "recycle_index", "\n if depth>=8 && step<8 {(lane+step)%8}", "\n if depth>=8 && step<8 {lane}"),
    ("velc-alloc", "pool_logic.rs", "recycle_slot", "135168=>Some(4)", "135168=>Some(3)"),
    ("velc-alloc", "allocator.rs", "retire", "while step < depth", "while step <= depth"),
    ("velc-alloc", "allocator.rs", "obtain", "if base.addr() != 0 {", "if base.addr() == 0 {"),
    ("velc-alloc", "allocator.rs", "allocate_zeroed", "BASE_ALIGN, false)", "BASE_ALIGN, true)"),
    ("velc-alloc", "allocator.rs", "allocate_zeroed", "mapped_len % 4096 != 0 {", "mapped_len % 4096 == 0 {"),
    ("velc-alloc", "allocator.rs", "allocate_zeroed", "zero(p, size,", "zero(p, size / 2,"),
    ("velc-alloc", "allocator.rs", "retire", "if h.mapped_len % 4096 != 0 {", "if h.mapped_len % 4096 == 0 {"),
    ("velc-alloc", "allocator.rs", "retire", "RECYCLED[i][j % 8][j / 8].put(h.base,", "RECYCLED[4 - i][j % 8][j / 8].put(h.base,"),
    ("velc-alloc", "allocator.rs", "retire", "DIRECT_PAGE_CACHE[0].put(h.base,", "DIRECT_PAGE_CACHE[0].put(p,"),
    ("velc-alloc", "allocator.rs", "retire", "unmap(h.base, h.mapped_len,", "unmap(p, h.mapped_len,"),
    ("velc-alloc", "allocator.rs", "retire", "unmap(h.base, h.mapped_len,", "unmap(h.base, h.requested,"),
    ("velc-alloc", "allocator.rs", "free", "if at.addr() != 0 {", "if at.addr() != 1 {"),
    ("velc-alloc", "allocator.rs", "realloc/2", "block_for(size,", "block_for(0,"),
    ("velc-alloc", "allocator.rs", "realloc/2", "reallocate_live(p, size,", "reallocate_live(p, 0,"),
    ("velc-alloc", "allocator.rs", "malloc_usable_size", "lookup(p, Tracked(block))", "lookup(core::ptr::null_mut(), Tracked(block))"),
    ("velc-alloc", "allocator.rs", "retire", "Ok(()) => return,", "Ok(()) => {},"),
    # A block goes back twice, or without a promise.
    ("velc-alloc", "allocator.rs", None, "", """fn twice(p: *mut u8, Tracked(own): Tracked<Option<Own>>)
    requires p@.addr != 0, own is Some, owns(own, p, own->0.size()),
{
    unsafe { free(p, Tracked(own)) };
    unsafe { free(p, Tracked(own)) };
}"""),
    ("velc-alloc", "allocator.rs", None, "", """fn stranger(p: *mut u8)
    requires p@.addr != 0,
{
    unsafe { free(p, Tracked(None)) };
}"""),
    ("velc-alloc", "usable.rs", None, "", """fn stranger(p: *mut u8) -> usize
    requires p@.addr == 1,
{
    lookup(p, Tracked(None))
}"""),
    # The state of a class after its lock was released, or with the wrong lock.
    ("velc-alloc", "guarded.rs", None, "", """fn late(g: &Guarded) {
    let mut hold = g.enter(None);
    g.leave(hold);
    let _ = hold.state_mut();
}"""),
    ("velc-alloc", "guarded.rs", None, "", """fn other(a: &Guarded, b: &Guarded) {
    let hold = a.enter(None);
    b.leave(hold);
}"""),
    ("velc-alloc", "guarded.rs", None, "", """fn any(g: &Guarded, state: State) {
    let mut hold = g.enter(None);
    *hold.state_mut() = state;
    g.leave(hold);
}"""),
    ("velc-alloc", "block.rs", "header_of", "p.addr() - 24", "p.addr() - 32"),
    ("velc-alloc", "pool.rs", "take", "base.addr() + place.data)", "base.addr() + place.data + 16)"),
    ("velc-alloc", "pool.rs", "take", "base.addr() + place.head)", "base.addr())"),
    ("velc-alloc", "pool.rs", "take", "mapped_len: g.stride,", "mapped_len: size,"),
    ("velc-alloc", "pool.rs", "take", "requested: size }", "requested: 0 }"),
    ("velc-alloc", "pool.rs", "take", "g.stride, g.slab)", "g.stride - SLOT_OFFSET, g.slab)"),
    ("velc-alloc", "pool.rs", "map_slab", "map(layout.slab)", "map(layout.stride - SLOT_OFFSET)"),
    ("velc-alloc", "pool.rs", "put", "self.geometry.stride, self.geometry.slots);", "self.geometry.stride - SLOT_OFFSET, self.geometry.slots);"),
    ("velc-alloc", "pool.rs", "put", "if class.trim && self.ids.reset_idle(self.geometry.slots) {", "if class.trim {"),
    ("velc-alloc", "pool.rs", "put", "unmap(self.base, self.geometry.slab,", "unmap(self.base, self.geometry.stride - SLOT_OFFSET,"),
    # A slab that is gone stays in the class.
    ("velc-alloc", "pool.rs", None, "            self.base = ptr::null_mut();\n", ""),
    # A class does not know that a slot came back.
    ("velc-alloc", "pool.rs", None, "        hold.state_mut().put(self, data, Tracked(block));\n",
     "        let state = hold.state_mut();\n        state.ids.recycled = 0;\n"),
    ("velc-alloc", "pool.rs", "map_slab", "self.geometry = *layout;", "self.geometry = *layout; self.geometry.slots += 1;"),
    ("velc-alloc", "pool.rs", None, "        Class::new(64, SMALL_SLAB),\n        Class::new(128, SMALL_SLAB),",
     "        Class::new(128, SMALL_SLAB),\n        Class::new(64, SMALL_SLAB),"),
    ("velc-alloc", "pool.rs", None, "        Class::new(16, SMALL_SLAB),", "        Class::new(24, SMALL_SLAB),"),
    ("velc-alloc", "pool.rs", None, "        Class::new(16, SMALL_SLAB),", "        Class::new(16, BURST_SLAB),"),
    ("velc-alloc", "pool.rs", "publish", "size_of::<Class>()", "size_of::<State>()"),
    ("velc-alloc", "pool.rs", "publish", "Class::configured(layout.stride - SLOT_OFFSET,", "Class::configured(16,"),
    ("velc-alloc", "pool.rs", "lane_hint", "    word ^ lane\n", "    word | lane\n"),
    ("velc-alloc", "pool.rs", "search", "let mut vacant = None;", "let mut vacant = Some(count);"),
    ("velc-alloc", "pool_logic.rs", "take", "self.recycled = last;", ""),
    ("velc-alloc", "pool_logic.rs", "put", "self.recycled += 1;", ""),
    ("velc-alloc", "pool_logic.rs", "slot_of", "if i >= slots { return None; }", ""),
    ("velc-alloc", "pool_logic.rs", "slot_of", "if s % stride != 0 { return None; }", ""),
    ("velc-alloc", "resize_tx.rs", "capacity", "if h.mapped_len % 4096 != 0 {", "if h.mapped_len < 4096 || h.requested == 0 {"),
    ("velc-alloc", "resize_tx.rs", "capacity", "remaining(h.base.addr(), p.addr(), h.mapped_len)", "remaining(h.base.addr(), h.base.addr(), h.mapped_len)"),
    ("velc-alloc", "resize_tx.rs", "keep_in_place", ".requested = size;", ".mapped_len = size;"),
    ("velc-alloc", "resize_tx.rs", "execute", "if needed <= room {", "if needed <= room + 1 {"),
    ("velc-alloc", "resize_tx.rs", "execute", "copy(p, next, n,", "copy(p, next, 0,"),
    ("velc-alloc", "resize_tx.rs", "execute", "copy(p, next, n,", "copy(p, next, size,"),
    ("velc-alloc", "resize_tx.rs", "execute", "if next.addr() == 0 {", "if next.addr() == 1 {"),
    ("velc-alloc", "resize_tx.rs", "grow", "base.addr() + 8)", "base.addr())"),
    ("velc-alloc", "resize_tx.rs", "grow", "mapped_len: len,", "mapped_len: h.mapped_len,"),
    ("velc-alloc", "resize_tx.rs", "grown_extent", "||off!=32", ""),
    ("velc-alloc", "resize_tx.rs", "grown_extent", "old%4096!=0||", ""),
    ("velc-alloc", "usable.rs", "lookup", "if p.addr() == 0 { return 0; }", ""),
    ("event", "standalone.rs", "fd_signal_args", "signal_set,8,if modern", "signal_set,16,if modern"),
    ("posixmq", "standalone.rs", "name_skip", "{1} else {0} }", "{0} else {1} }"),
    ("filexfer", "standalone.rs", "splice_args", "{[fd_word(i),ip,fd_word(o),op,", "{[fd_word(i),op,fd_word(o),ip,"),
    ("posix", "checks.rs", "statx_legacy", "{ raw_errno(raw)==ENOSYS }", "{ raw_errno(raw)==EINVAL }"),
    ("velc-net", "protocol.rs", "take", "Some((at,at+1))", "Some((at,at))"),
    ("velc-net", "protocol.rs", "plan", "None if n!=0=>(n,Some(n-1),false)", "None if n!=0=>(0,Some(n-1),false)"),
    ("inotify", "standalone.rs", "retry", "{flags==0 && err(r)==38}", "{flags!=0 && err(r)==38}"),
    ("netdb", "service.rs", "buffer", "let used=pad+16;", "let used=pad+17;"),
    ("netdb", "service.rs", "port_next", "{status!=0}", "{status==0}"),
    ("netdb", "service.rs", "clean", "            return i+1;\n", "            return i;\n"),
    ("netdb", "service.rs", "field", "|| stop>124 ", ""),
    ("netdb", "service.rs", "field", "if word==limit {return None;}", ""),
    ("netdb", "service.rs", "by_name", "while found<2 &&", "while found<=2 &&"),
    ("netdb", "service.rs", "by_port", "&& word<32 ", "&& word<=32 "),
    ("netdb", "service.rs", "alias_list", "rest.split(16)", "rest.split(8)"),
    ("netdb", "service.rs", "alias_list", "buf.split(from)", "buf.split(0)"),
    ("netdb", "service.rs", "name_port", "if !fits(len,space) {return ERANGE;}", ""),
    ("netdb", "service.rs", "name_port", "    name.set(len,0);\n", ""),
    ("netdb", "local.rs", "next", "if used==127 ||", "if used==128 ||"),
    ("netdb", "local.rs", "next", "if self.at==self.end {", "if self.at>self.end {"),
    ("netdb", "local.rs", "next", "                self.end=r as usize;\n", ""),
    ("netdb", "hostent.rs", "put_string", "    to.set(n,0);\n", "    to.set(n+1,0);\n"),
    ("netdb", "hostent.rs", "put_addresses", "left.split(width)", "left.split(4)"),
    ("netdb", "hostent.rs", "put_addresses", "    list.set(n,ptr::null_mut());\n", ""),
    ("netdb", "hostent.rs", "pack", "rest.split(canonical.len()+1)", "rest.split(canonical.len())"),
    ("netdb", "hostent.rs", "pack", "rest.split(p.data-p.list)", "rest.split(8*n)"),
    ("netdb", "hostent.rs", "reverse_pack", "buf.split(from)", "buf.split(0)"),
    ("netdb", "hostent.rs", "reverse_store", "if !reverse_name_fits(0,name.len(),bytes) {return false;}", ""),
    ("netdb", "standalone.rs", "names", "else if n>48 {48}", ""),
    ("netdb", "standalone.rs", "fill", "None=>ptr::null_mut()}", "None=>nodes.spot(0)}"),
    ("netdb", "standalone.rs", "fill", "            j+=1;\n", "            j+=2;\n"),
    ("netdb", "standalone.rs", "fill", "    text.set(length,0);\n", "    text.set(length+1,0);\n"),
    ("netdb", "standalone.rs", "sock_of", "node.addr()+48", "node.addr()+40"),
    ("netdb", "standalone.rs", "append_num", "count>size-len", "count>size"),
    ("netdb", "standalone.rs", "append_scope", "if text.len()>255-len {return None;}", ""),
    ("netdb", "standalone.rs", "hand_out", "if !copyable(len,to.len() as u32) {return false;}", ""),
    ("netdb", "standalone.rs", "describe", "if family==INET6 {", "if family!=INET6 {"),
    ("netdb", "standalone.rs", "allocate", "heap::obtain::<u8>(size)", "heap::obtain::<u8>(size-1)"),
    ("netdb", "standalone.rs", "allocate", "if from==0 || from>usize::MAX-size {", "if from>usize::MAX-size {"),
    ("netdb", "standalone.rs", "allocate", "block.with_addr(from+264)", "block.with_addr(from+256)"),
    ("netdb", "standalone.rs", "allocate", "Room::of(canon,256,", "Room::of(canon,257,"),
    ("netdb", "standalone.rs", "without", "Ok(narrowed(family,candidate))", "Ok((family,true))"),
    ("netdb", "standalone.rs", "name_info", "if len==0 || sl<len {return FAMILY;}", "if sl<len {return FAMILY;}"),
    ("netdb", "service.rs", "number", "text.beyond(end)", "text.beyond(end+1)"),
    ("netdb", "service.rs", "decimal", "Ghost(zero-from)", "Ghost(zero)"),
    ("netdb", "local.rs", "next", "            used+=1;\n", ""),
    ("velc-base", "caller.rs", "split", "requires k <= self.all().len(),", ""),
    ("velc-base", "caller.rs", "spot", "requires i <= self.all().len(),", ""),
    ("postimer", "callback.rs", "pack", "0x8000_0000_0000_0000 | (address >> 1)\n", "address >> 1\n"),
    ("cat", "standalone.rs", "snapshot_fd", "Some(mut m)=region(n)", "Some(mut m)=region(n-20)"),
    ("cat", "standalone.rs", "read_into", " || r as usize>left", ""),
    ("cat", "standalone.rs", "expand", "if p>=template.len(){break;}", ""),
    ("cat", "standalone.rs", "expand", "if from<lang.len(){tail(lang,from+1)}else{tail(lang,from)}", "tail(lang,from+1)"),
    ("cat", "standalone.rs", "expand", "if !path_room(i,text.len()){return None;}", ""),
    ("cat", "standalone.rs", "expand", " *at_mut(out,i)=0;\n", ""),
    ("cat", "standalone.rs", "search", "  if !more{break;}\n", ""),
    ("cat", "gettext.rs", "open_catalog", "if part.len()>=4400-used {return None;}", "if part.len()>4400-used {return None;}"),
    ("cat", "gettext.rs", "open_catalog", "    *at_mut(&mut path,used)=0;\n", ""),
    ("cat", "gettext.rs", "read_file", "mode&0xf000!=0x8000 || len==0", "mode&0xf000!=0x8000"),
    ("cat", "gettext.rs", "load", "        with=next;\n", ""),
    ("cat", "gettext.rs", "number", "text.len()>0 && *at(text,0)==b'-'", "*at(text,0)==b'-'"),
    ("cat", "gettext.rs", "plural_forms", "        if end==rest.len() {return (count,b\"n!=1;\");}\n", ""),
    ("cat", "gettext.rs", "plural_forms", "if end<rest.len() {", "{"),
    ("cat", "gettext.rs", "choice", "        if length==t.len()-from {return None;}\n", ""),
    ("cat", "gettext.rs", "lookup", "let text=tail(t,first);", "let text=head(t,first);"),
    # Bytes of a mapping that nobody has, or of another length.
    # A block that is given back twice.
    ("cat", "gettext.rs", "select", "discard(dir);", "discard(name);"),
    ("cat", "gettext.rs", "read_file", "        discard(b);\n        return None;\n", "        discard(b);\n"),
    ("cat", "standalone.rs", "bytes", "  proof{use_type_invariant(self);}\n", ""),
    ("cat", "standalone.rs", "seal", "n:Ghost(own.n as int),", "n:Ghost(own.n as int+1),"),
    ("cat", "standalone.rs", "message", "d.addr()+PREFIX+at", "d.addr()+at"),
    ("velc-base", "caller.rs", "tail", "    requires k <= s.len(),\n", ""),
    ("execpath", "standalone.rs", "candidate", "if segment>=limit {None}", "if segment>limit {None}"),
    ("execpath", "standalone.rs", "walk", "            room.set(end-1,0);\n", ""),
    ("execpath", "standalone.rs", "walk", "room.copy_at(offset,name);", "room.copy_at(end,name);"),
    ("execpath", "standalone.rs", "walk", "            room.copy(head(tail(path,from),part));\n", ""),
    ("execpath", "standalone.rs", "walk", "        if from==path.len() {return last_errno(errno,seen);}\n", ""),
    ("velc-base", "caller.rs", "copy_at", "requires k + from.len() <= old(self).all().len(),", ""),
    ("procfd", "standalone.rs", "name_terminal", "    if n<0 {return errno();}\n", ""),
    ("procfd", "standalone.rs", "name_terminal", "    if code!=0 {return code;}\n", ""),
    ("procfd", "standalone.rs", "name_terminal", "    out.set(n,0);\n", ""),
    ("confquery", "standalone.rs", "getpagesize", "page_size(auxv::find(6).0)", "page_size(auxv::find(6).0) & 0"),
    ("sysadmin", "standalone.rs", "issetugid", "find(14).0) as i32", "find(14).0) as i32 * 2"),
    ("thread_meta", "reference_disposition.rs", "pthread_getconcurrency", "{\n    0\n}", "{\n    1\n}"),
    ("thread_meta", "reference_disposition.rs", "pthread_mutex_getprioceiling", "{\n    EINVAL\n}", "{\n    0\n}"),
    ("thread_meta", "reference_disposition.rs", "pthread_mutex_setprioceiling", "{\n    EINVAL\n}", "{\n    0\n}"),
    ("thread_meta", "reference_disposition.rs", "pthread_setconcurrency", "concurrency_result(value)", "concurrency_result(0)"),
    ("confquery", "standalone.rs", "answer", "head(&path,copied)", "head(&path,copied+2)"),
    ("confquery", "standalone.rs", "answer", "out.set(copied,0);", "out.set(copied+1,0);"),
    ("posix", "posix.rs", "hand_over", "head(&name.bytes, name.count)", "head(&name.bytes, 65)"),
    ("posix", "checks.rs", "previous_alarm", "else {low+1};\n    (", "else {low};\n    ("),
    ("thread_meta", "standalone.rs", "short", "while n<16 && ", "while n<=16 && "),
    ("thread_meta", "standalone.rs", "short", "name.item(n)!=0", "name.item(n)!=1"),
    ("makeshim", "standalone.rs", "give", "loads[i])", "loads[0])"),
    ("makeshim", "standalone.rs", "give", "while i<n\n", "while i<=n\n"),
    ("velc-bytes", "wmem.rs", "first", "while i<n\n", "while i<=n\n"),
    ("velc-bytes", "wmem.rs", "first", "return Some(i);", "return None;"),
    # The entry has to ask for what the function below it needs.
    ("velc-c", "pthread.rs", "pthread_getattr_default_np", "write_defaults(a, live_defaults(headers), Tracked(p))", "write_defaults(a, live_defaults(headers), Tracked(p)) ^ 1"),
    ("velc-c", "pthread.rs", "pthread_attr_init", "old(p).ptr() == a", "old(p).ptr() != a"),
    ("velc-c", "pthread.rs", "write_defaults", "ptr_mut_write(a, Tracked(p), image);", ""),
    ("velc-c", "pthread.rs", "pthread_attr_setdetachstate", "IntAttr::Detach, n", "IntAttr::Inherit, n"),
    ("velc-c", "pthread.rs", "pthread_attr_setschedparam", "IntAttr::Priority, *param", "IntAttr::Priority, 0"),
    ("velc-c", "pthread.rs", "pthread_attr_setstack", "Some(addr as usize)", "None"),
    ("velc-c", "pthread.rs", "pthread_rwlockattr_setpshared", "rwlockattr_setpshared(a, mode)", "rwlockattr_setpshared(a, 0)"),
    ("velc-c", "pthread.rs", "pthread_attr_getguardsize", "old(p).ptr() == out", "old(p).ptr() != out"),
    ("velc-c", "pthread.rs", "pthread_attr_getstack", "if status == 0 {", "if status != 0 {"),
    ("velc-c", "pthread.rs", "pthread_mutexattr_getrobust", "decode_mutex_robust(*a)", "decode_mutex_protocol(*a)"),
    ("velc-c", "pthread.rs", "pthread_mutexattr_init", "ptr_mut_write(a, Tracked(p), value);", "ptr_mut_write(a, Tracked(p), 1);"),
    ("velc-c", "pthread.rs", "pthread_rwlockattr_init", "ptr_mut_write(a, Tracked(p), rwlock::fresh_attribute());", ""),
    ("velc-c", "wchar.rs", "wmemchr", " && wmem::readable(*words->0, source, n as int)", ""),
    ("velc-c", "wchar.rs", "wmemcmp", " && wmem::readable(*words->0, b, n as int)", ""),
    ("velc-c", "string.rs", "strdup", "requires 0 < p@.addr < usize::MAX,", "requires p@.addr != 0,"),
    ("velc-c", "string.rs", "strndup", "requires n == 0 || 0 < p@.addr < usize::MAX,", "requires true,"),
    ("velc-bytes", "wmem.rs", "cmp", "{-1}else{1}", "{1}else{-1}"),
    ("velc-bytes", "wmem.rs", "cmp", "read_word(b,i,", "read_word(a,i,"),
    ("velc-bytes", "wmem.rs", "wmemchr", " || span(n).is_none()", ""),
    ("velc-bytes", "wmem.rs", "wmemcmp", "cmp(a, b, n, Tracked(words))", "cmp(a, b, n + 1, Tracked(words))"),
    ("namedsem", "standalone.rs", "shared", "at_mut(&mut p,9+k)", "at_mut(&mut p,8+k)"),
    ("namedsem", "standalone.rs", "shared", "p[8]=47;", ""),
    ("namedsem", "standalone.rs", "shared", "requires 1<=name.len()<=255\n", "requires 1<=name.len()<=257\n"),
    ("velc-bytes", "wmem.rs", "fill", "while i<n\n", "while i<=n\n"),
    ("velc-bytes", "wmem.rs", "fill", "to.set(i,v);", "to.set(0,v);"),
    ("msg", "standalone.rs", "clear", "while p+16<=n", "while p<=n"),
    ("msg", "standalone.rs", "clear", "        p=next;\n", ""),
    ("msg", "standalone.rs", "step", "len>cap-pos", "false"),
    ("msg", "standalone.rs", "send_all", "while i<n\n", "while i<=n\n"),
    # The length that sendmsg stored is not the one from before.
    ("msg", "standalone.rs", "send_all", "    i as i32\n}", "    assert(room.all()==all.all());\n    i as i32\n}"),
    ("msg", "standalone.rs", "clear_all", "while i<n\n", "while i<=n\n"),
    ("net_unit", "ip.rs", "write_text", "            to.set(n,0);\n            true", "            to.set(n+1,0);\n            true"),
    ("net_unit", "ip.rs", "read_address", "Room::new(dst,16)", "Room::new(dst,15)"),
    ("net_unit", "query.rs", "question", "else {dest.len() as i32}", "else {dest.len() as i32+1}"),
    ("mb", "locale_ext.rs", "const", "decimal_point: &[b'.', 0]", "decimal_point: &[b',', 0]"),
    ("mb", "locale_ext.rs", "const", "flags: C_POSIX_FLAGS }", "flags: [C_POSIX_FLAGS[0] - 1; 14] }"),
    ("mb", "uchar.rs", "save_high", "Some((c as u32-0xd7c0)*1024)", "Some((c as u32-0xd7c0)*1023)"),
    ("mb", "lib.rs", "length_tag", "{0x030c0000} else", "{0x03000000} else"),
    # A byte behind the bound or the zero, a character behind the room, and wrong counts.
    ("mb", "lib.rs", "decode", "while i<n&&p.left!=0", "while p.left!=0"),
    ("mb", "lib.rs", "decode", "    if n==0 {\n        return (MORE,0);\n    }\n", ""),
    ("mb", "lib.rs", "decode", "    (i,p.v)", "    (i+1,p.v)"),
    ("mb", "lib.rs", "receive", "Room::new(d,1)};\n        to.set(0,", "Room::new(d,1)};\n        to.set(1,"),
    ("mb", "lib.rs", "encode", "Some(b)=>([b,0,0,0],1)", "Some(b)=>([b,0,0,0],5)"),
    ("mb", "lib.rs", "emit", "if n>1 {to.set(from+1,out[1]);}", "if n>1 {to.set(from+2,out[1]);}"),
    ("mb", "lib.rs", "emit", "if n>3 {", "if n>2 {"),
    ("mb", "lib.rs", "send", "Room::new(d,n)", "Room::new(d,1)"),
    ("mb", "lib.rs", "narrow", "if k>n-i {", "if k>n-i+1 {"),
    ("mb", "lib.rs", "narrow", "        i+=k;", "        i+=k+1;"),
    ("mb", "lib.rs", "narrow", "while counting||i<n", "while counting||i<=n"),
    ("mb", "lib.rs", "narrow_part", "if n>bytes-i {", "if n>bytes {"),
    ("mb", "lib.rs", "narrow_part", "        wide-=1;", ""),
    ("mb", "lib.rs", "widen", "while COUNTING||i<n", "while COUNTING||i<=n"),
    ("mb", "lib.rs", "widen", "        p.advance(k);", "        p.advance(k+1);"),
    ("mb", "lib.rs", "widen_part", "        bytes-=k;", ""),
    ("mb", "lib.rs", "widen_part", "while bytes!=0&&(COUNTING||i<wide)", "while bytes!=0"),
    ("mb", "uchar.rs", "receive16", "if r<=4 && c<=0x10ffff {", "if r<=4 {"),
    ("mb", "uchar.rs", "receive16", ",n!=0 ==> 0<s@.addr<usize::MAX", ""),
    # The array of a caller that may end early.
    ("velc-base", "caller.rs", "item", "        requires i <= self.rest().len(), i < self.left(),\n", "        requires i <= self.rest().len(),\n"),
    ("velc-base", "caller.rs", "advance", "        requires k <= old(self).rest().len(),\n", ""),
    ("velc-base", "caller.rs", "advance", "from: Ghost(self.from@ + k)", "from: Ghost(self.from@)"),
    ("velc-base", "caller.rs", "span", "most: Ghost(usize::MAX + self.from@)", "most: Ghost(self.n@)"),
    ("termios", "standalone.rs", "cfgetospeed", "p.addr() + 8", "p.addr() + 4"),
    ("termios", "standalone.rs", "name_bytes", "rest != 0 && len < 20", "len < 20"),
    ("termios", "standalone.rs", "name_bytes", "    let mut len = 10usize;", "    let mut len = 11usize;"),
    ("termios", "standalone.rs", "name_bytes", "    while i > 9\n", "    while i > 10\n"),
    ("termios", "standalone.rs", "name_bytes", "        left = next;", "        left = next + 1;"),
    ("termios", "standalone.rs", "__ptsname_r", "Room::new(p as *mut u8, n + 1)", "Room::new(p as *mut u8, n)"),
    ("termios", "standalone.rs", "__ptsname_r", "    if cap != 0 {", "    if e == 0 || cap == 0 {"),
    ("termios", "standalone.rs", "__ptsname_r", "room.set(n, 0);", "room.set(cap, 0);"),
    ("termios", "standalone.rs", "give", "Room::new(to as *mut u8, 20)", "Room::new(to as *mut u8, len)"),
    ("linux", "path.rs", "saved", "request::<u8>(path.len())", "request::<u8>(path.len() / 2)"),
    ("linux", "path.rs", "saved", "    if at.addr() != 0 {", "    if path.len() != 0 {"),
    ("linux", "path.rs", "directory", "n == 0 || n > size || !checks", "n > size || !checks"),
    ("linux", "path.rs", "directory", "n > size ||", ""),
    ("linux", "path.rs", "getcwd", "Room::new(out as *mut u8, extent(n))", "Room::new(out as *mut u8, n)"),
    ("linux", "path.rs", "realpath", "Room::new(out as *mut u8, n)", "Room::new(out as *mut u8, n - 1)"),
    ("linux", "path.rs", "realpath", "    if filename.addr() == 0 {", "    if out.addr() == 0 {"),
    ("linux", "path.rs", "resolve", "    if n >= PATH_MAX {", "    if n > PATH_MAX {"),
    ("linux", "path.rs", "resolve", "place(&mut rest.buf, PATH_MAX - n, filename)", "place(&mut rest.buf, ROOM + 1 - n, filename)"),
    ("linux", "path.rs", "resolve", "out.append(end, name);", "out.append(next, name);"),
    ("linux", "path.rs", "resolve", "out.set(next, 0);", "out.set(end, 0);"),
    ("linux", "path.rs", "resolve", "read_link(out.backing(),", "read_link(out.prefix(next + 1),"),
    ("linux", "path.rs", "resolve", "&mut rest.buf, room);", "&mut rest.buf, ROOM + 1);"),
    ("linux", "path.rs", "resolve", "                if r == 0 {\n                    return Err(checks::ENOENT);\n                }\n", ""),
    ("linux", "path.rs", "resolve", "shift(&mut rest.buf, 0, rest.at, r);", "shift(&mut rest.buf, 0, room, r);"),
    ("linux", "path.rs", "resolve", "            unchecked = rest.at != PATH_MAX;", "            unchecked = true;"),
    ("linux", "path.rs", "resolve", "        rest.at = start + n;", "        rest.at = start;"),
    ("linux", "path.rs", "resolve", "if len - cut < 3 { len } else { cut + 3 }", "cut + 3"),
    ("linux", "path.rs", "resolve", "out.set(total - 1, 0);", "out.set(total, 0);"),
    ("linux", "path.rs", "resolve", "out.slide(cut, base, len - cut);", "out.slide(cut, base, len);"),
    ("linux", "checks.rs", "memory_pages", "free.wrapping_add(buffers)", "buffers.wrapping_add(buffers)"),
    ("linux", "checks.rs", "extra_conf", "ExtraConf::Constant(1),", "ExtraConf::Constant(-1),"),
    ("gamma", "standalone.rs", "dispatch", "ix<0x3c90_0000 {", "ix<0x3c80_0000 {"),
    ("gamma", "standalone.rs", "factorial_slot", "1..=23=>", "1..=22=>"),
    # Damaged DNS messages: bounds, and loops of references without the counter.
    ("net_unit", "wire_names.rs", "expand", "        fuel-=1;\n", ""),
    ("net_unit", "wire_names.rs", "expand", "s.len()/2+s.len()%2;", "s.len();"),
    ("net_unit", "wire_names.rs", "expand", "if t>=s.len(){return None;}", ""),
    ("net_unit", "wire_names.rs", "expand", "n>=cap-out", "n>cap-out"),
    ("net_unit", "wire_names.rs", "expand", "n>=s.len()-(pos+1)", "n>s.len()-(pos+1)"),
    ("net_unit", "wire_names.rs", "expand", "end=Some(pos+2)", "end=Some(pos+1)"),
    ("net_unit", "wire_names.rs", "label", "while k<n\n", "while k<=n\n"),
    ("net_unit", "wire_names.rs", "expand", "            d.set(out,0);\n", ""),
    ("net_unit", "wire_names.rs", "usable", "if space>254 {254}", "if space>255 {255}"),
    ("net_unit", "wire_names.rs", "message", "if end.addr()>begin.addr() {end.addr()-begin.addr()} else {0}", "end.addr().wrapping_sub(begin.addr())"),
    ("net_unit", "wire.rs", "ns_put16", "ptr_mut_write(p as *mut [u8; 2]", "ptr_mut_write(p.with_addr(p.addr() ^ 1) as *mut [u8; 2]"),
    ("net_unit", "wire.rs", "load32", "*at(s, 3)", "*at(s, 4)"),
    ("net_unit", "wire_comp.rs", "compress", "requires 0<src@.addr<usize::MAX,", "requires src@.addr!=0,"),
    ("net_unit", "wire_comp.rs", "compress", "if s.len()>253 {return -1;}", "if s.len()>254 {return -1;}"),
    ("net_unit", "wire_comp.rs", "compress", "if space<=0 {return -1;}", "if space<0 {return -1;}"),
    ("net_unit", "wire_comp.rs", "distance", "{to.saturating_sub(from)}", "{to-from}"),
    ("net_unit", "wire_comp.rs", "compress", "if hint.addr()==0 {break;}", ""),
    ("net_unit", "wire_comp.rs", "compress", "                used+=1;\n", ""),
    ("net_unit", "wire_comp.rs", "remember", "out.set(used+1,null_mut());", "out.set(used+2,null_mut());"),
    ("net_unit", "wire_comp.rs", "append_hint", "slots-used>1", "slots-used>=1"),
    ("net_unit", "wire_comp.rs", "improved", "matching(s,labels,n,packet", "matching(s,labels,127,packet"),
    ("net_unit", "wire_comp.rs", "text_marks", "        p+=1;\n", ""),
    ("net_unit", "wire_comp.rs", "text_marks", "ascii_label(s,p)", "ascii_label(s,0)"),
    ("net_unit", "wire_records.rs", "parse", "if section<0 || section>=4", "if section<0 || section>4"),
    ("net_unit", "wire_records.rs", "parse", "h.cursor=spot(begin,k.next);", "h.cursor=spot(begin,k.next+1);"),
    ("net_unit", "wire_records.rs", "parse", "r.data=Some(h.cursor);", "r.data=Some(spot(begin,next));"),
    ("net_unit", "wire_names.rs", "skip", "octets(s.len(),pos,step)", "octets(s.len(),pos,step-1)"),
    ("net_unit", "wire_names.rs", "skip", "octets(s.len(),pos,2)", "octets(s.len(),pos,1)"),
    ("net_unit", "wire_names.rs", "skip", "        pos+=step;\n", ""),
    ("net_unit", "wire_records.rs", "advance", "len>limit-at", "len>limit-at+1"),
    ("net_unit", "wire_records.rs", "get16", "s.get(at+1)", "s.get(at)"),
    ("net_unit", "wire_records.rs", "skip", "        i+=1;\n", ""),
    ("net_unit", "wire_records.rs", "skip", "get16(s,data-2)", "get16(s,data-1)"),
    ("net_unit", "wire_records.rs", "layout", "        i+=1;\n", ""),
    ("net_unit", "wire_records.rs", "layout", "complete:at==s.len()", "complete:at<=s.len()"),
    ("net_unit", "wire_records.rs", "publish_sections", "let at = if counts[i] == 0 { null() }", "let at = if counts[i] == 0 { begin }"),
    ("net_unit", "ether.rs", "parse", "if i != 0 { text.skip(); }", "text.skip();"),
    ("net_unit", "ether.rs", "parse", "while i < 6\n", "while i <= 6\n"),
    ("net_unit", "ether.rs", "read_address", "Room::new(output, 6)", "Room::new(output, 5)"),
    ("net_unit", "ether.rs", "write_address", "Room::new(output, 18)", "Room::new(output, 17)"),
    ("net_unit", "ether.rs", "write_address", "out.set(at + 2, 0);", "out.set(at + 3, 0);"),
    ("net_unit", "legacy.rs", "read_dots", "if next==0 {return", "if next==0 && i==3 {return"),
    ("net_unit", "legacy.rs", "read_dots", "while i<4\n", "while i<=4\n"),
    ("net_unit", "legacy.rs", "read_address", "Room::new(d,4)", "Room::new(d,3)"),
    ("net_unit", "sockets.rs", "connected", "if r < checks::ERR_START {", "if result != 0 {"),
    ("net_unit", "sockets.rs", "connected", "Room::new(pair, 2)", "Room::new(pair, 1)"),
    ("net_unit", "sockets.rs", "ret", "if e != 0 {", "if e > 1 {"),
    ("net_unit", "wire_records.rs", "tail", "advance(at,6,s.len())", "advance(at,5,s.len())"),
    ("net_unit", "wire_records.rs", "choose_index", "n<i32::from(limit)", "n<=i32::from(limit)"),
    ("resolver", "query.rs", "after_name", "s.len() - at < need", "s.len() - at + 1 < need"),
    ("resolver", "query.rs", "after_name", "        at += 1;\n", ""),
    ("resolver", "query.rs", "new", "after_name(s, at, 6)", "after_name(s, at, 5)"),
    ("resolver", "query.rs", "next", "len > s.len() - at", "len > s.len() - at + 1"),
    ("resolver", "query.rs", "next", "        self.left = left;\n", ""),
    ("resolver", "query.rs", "next", "after_name(s, self.at, 12)", "after_name(s, self.at, 10)"),
    ("resolver", "name.rs", "collect", "count >= MAX_ADDRESSES", "count > MAX_ADDRESSES"),
    ("resolver", "name.rs", "valid_host", "name.len() >= 255", "name.len() >= 257"),
    ("resolver", "name.rs", "text", "if b == 0 { break; }", "if b == 0 {}"),
    ("resolver", "transport.rs", "reply_head", "got > answer.len()", "got > answer.len() + 1"),
    ("resolver", "transport.rs", "split", "rest < room", "rest <= room + 1"),
    ("resolver", "transport.rs", "tcp_step", "if total < 13 {", "if total < 12 {"),
    ("resolver", "transport.rs", "tcp_complete", "got < room + 2)\n}", "got < room + 1)\n}"),
    ("resolver", "transport.rs", "receive_all", "at_mut(items, i).len = got;", "at_mut(items, i).len = got + 1;"),
    ("resolver", "transport.rs", "receive_all", "if i > slot {", "if true {"),
    ("resolver", "transport.rs", "receive_all", "if *failures > 0 {", "{"),
    ("resolver", "transport.rs", "transfer", "split(t.got, item.answer.len())", "(2, t.got)"),
    ("resolver", "transport.rs", "transfer", "item.len = total;", "item.len = t.got;"),
    ("resolver", "transport.rs", "asked", "from = i + 1;", "from = i + 2;"),
    ("resolver", "transport.rs", "asked", "if asks(at(items, i).query, id0, id1)", "if i > 0 && asks(at(items, i).query, id0, id1)"),
    ("resolver", "transport.rs", "encode", "put(&mut to, 24,", "put(&mut to, 20,"),
    ("resolver", "transport.rs", "open", "to[i] = encode(family, &servers[i]);", "to[i] = encode(AF_INET, &servers[i]);"),
    ("resolver", "transport.rs", "be_bytes", "(n / 256 % 256) as u8, (n % 256) as u8", "(n % 256) as u8, (n / 256 % 256) as u8"),
    ("resolver", "conf.rs", "byte", "0 < n && n <= BLOCK as isize", "0 < n"),
    ("resolver", "conf.rs", "byte", "if self.filled == 0 { return None; }", ""),
    ("resolver", "conf.rs", "next", "used < size - 1", "used < size"),
    ("resolver", "conf.rs", "next", "if b == 0 && end == size", "if b == 0"),
    ("resolver", "conf.rs", "literal", "text.len() >= 512", "text.len() > 512"),
    ("resolver", "conf.rs", "configure", "if c.count < 3 {", "if c.count <= 3 {"),
    ("strftime", "standalone.rs", "slot", "if used<n {Some(used)}", "if used<=n {Some(used)}"),
    ("strftime", "standalone.rs", "terminator", "else {Some(n-1)}", "else {Some(n)}"),
    ("strftime", "standalone.rs", "byte", "        self.u=used;\n", ""),
    ("strftime", "standalone.rs", "bytes", "while i<s.len()", "while i<=s.len()"),
    ("strftime", "standalone.rs", "text", "            s.skip();\n", ""),
    ("strftime", "standalone.rs", "stop", "if let Some(k)=terminator(self.u,self.room.len()) {self.room.set(k,0);}", ""),
    ("strftime", "standalone.rs", "number", "while digits<20", "while digits<21"),
    ("strftime", "standalone.rs", "number", "            digits-=1;\n", ""),
    ("strftime", "standalone.rs", "pieces", "s.len()-i>=2", "s.len()-i>=1"),
    ("strftime", "standalone.rs", "year_width", "end-from>=2", "end-from>=1"),
    ("strftime", "standalone.rs", "year_width", "if end>0 &&", "if"),
    ("strftime", "standalone.rs", "iso_week", "wrapping_add(371)", "wrapping_add(372)"),
    ("strftime", "standalone.rs", "expansion", "        _=>false,\n    }\n}", "        _=>true,\n    }\n}"),
    ("strftime", "standalone.rs", "run", "            o.stop();\n            return", "            return"),
    # A format of a locale that is inside itself.
    ("strftime", "standalone.rs", "localized", "    if levels==0 {return false;}\n", ""),
    ("strftime", "standalone.rs", "localized", "run(&mut part,format,t,loc,levels-1)", "run(&mut part,format,t,loc,levels)"),
    ("strftime", "standalone.rs", "localized", "loc,levels-1,Ghost(2))", "loc,levels,Ghost(4))"),
    ("strftime", "standalone.rs", "expansion", "b'R'=>pieces(o,t,&[b'%',b'H',", "b'R'=>pieces(o,t,&[b'%',b'R',"),
    ("strftime", "standalone.rs", "name_of", "if i>=names.len()", "if i>names.len()"),
    ("strftime", "standalone.rs", "field_digits", "        f.skip();\n", ""),
    ("strftime", "wide.rs", "push", "        self.used=i+1;\n", ""),
    ("strftime", "wide.rs", "finish", "{self.room.set(i,0);}", "{self.room.set(i,1);}"),
    ("strftime", "wide.rs", "append", "while from<count &&", "while"),
    ("strftime", "wide.rs", "convert", "    *at_mut(&mut bytes,end)=0;\n", ""),
    ("resolver", "conf.rs", "configure", "while i < 255 &&", "while i < 256 &&"),
    ("resolver", "conf.rs", "keyword", "&& word.len() < line.len() &&", "&& word.len() <= line.len() &&"),
    ("resolver", "conf.rs", "option", "while !option_at(line, at, name)", "while at < last && !option_at(line, at, name)"),
    ("resolver", "name.rs", "uncommented", "if i == n { return n; }", ""),
    ("resolver", "name.rs", "push", "self.count < MAX_ADDRESSES {", "self.count <= MAX_ADDRESSES {"),
    ("resolver", "name.rs", "from_dns_search", ">= 256 - base.len() - 1", ">= 256 - base.len()"),
    ("resolver", "name.rs", "mapped_after", "run == 10 && a[10]", "run == 11 && a[10]"),
    ("resolver", "name.rs", "scope_of", "a[0] == 0xfe && a[1] & 0xc0 == 0x80 || local { 2 }", "a[0] == 0xfe && a[1] & 0xc0 == 0x80 || !local { 2 }"),
    ("resolver", "name.rs", "order", "while at > 0 &&", "while"),
    ("resolver", "name.rs", "map", "                kept += 1;\n", "                kept += 2;\n"),
    ("resolver", "query.rs", "send_from", "if n < room { n } else { room }", "n"),
    # The header that was read back from the buffer of the caller, which may be shorter.
    ("resolver", "query.rs", "send_from", "    // The buffer of the caller can be shorter than the header, so it is not read.\n    reply(&small, n as i32)",
     "    reply(unsafe { caller::filled(answer, room) }, n as i32)"),
    ("resolver", "query.rs", "query_domain", "domain.len() > 253 - name.len()", "domain.len() > 254 - name.len()"),
    ("resolver", "hostent.rs", "reverse_query", "    out[at] = 0;\n", ""),
    ("resolver", "hostent.rs", "reverse_hosts", "to - from < 256 {", "to - from < 257 {"),
    ("resolver", "query.rs", "make_from", "n <= 280 { Some(n as usize) }", "n <= 281 { Some(n as usize) }"),
    ("resolver", "query.rs", "make", "Ghost(zero)", "Ghost(zero + 1)"),
    ("resolver", "conf.rs", "interface", "Ghost(511 - at)", "Ghost(511)"),
    ("resolver", "kernel.rs", "milliseconds", "wrapping_mul(1000)", "wrapping_mul(100)"),
    ("resolver", "kernel.rs", "send_parts", "tail(body, skip)", "tail(body, skip + 1)"),
    ("resolver", "kernel.rs", "receive_parts", "tail_mut(prefix, head)", "tail_mut(prefix, head + 1)"),
    ("resolver", "kernel.rs", "source", "let mut size = len as u32;", "let mut size = len as u32 + 1;"),
    ("resolver", "hostent.rs", "renew", "heap::obtain::<u8>(size)", "heap::obtain::<u8>(size + 1)"),
    ("resolver", "hostent.rs", "renew", "        if block.addr() == 0 { return false; }\n", ""),
    ("resolver", "hostent.rs", "growing", "if !more || !slot.renew(size) {", "if more && !slot.renew(size) {"),
    # The last block is freed once, and only by the one who has the right to it.
    ("resolver", "hostent.rs", "clear", "            self.block = ptr::null_mut();\n", ""),
    ("resolver", "hostent.rs", "clear", "unsafe { heap::discard(block, self.size, Tracked(right)) }",
     "unsafe { heap::discard(block, self.size, Tracked(right)); heap::discard(block, self.size, Tracked(right)) }"),
    ("resolver", "hostent.rs", "clear", "unsafe { heap::discard(block,", "unsafe { heap::discard(block.with_addr(16),"),
    ("velc-base", "heap.rs", "array", "if at.addr() == 0 || at", "if at"),
    ("velc-base", "heap.rs", "array", "obtain::<T>(size)", "obtain::<T>(n)"),
    # What the C function wrote is not what was there before.
    ("resolver", "hostent.rs", "growing", "unsafe { by_name(name, family, slot.block, size, Tracked(slot.right.borrow_mut()), &mut result, &mut code) },",
     "{ let ghost was = slot.right@; let r = unsafe { by_name(name, family, slot.block, size, Tracked(slot.right.borrow_mut()), &mut result, &mut code) }; assert(slot.right@ == was); r },"),
    ("resolver", "hostent.rs", "growing", "by_address(address, len, family, slot.block, size, Tracked(slot.right.borrow_mut()), &mut result, &mut code)\n",
     "{ let ghost was = slot.right@; let r = by_address(address, len, family, slot.block, size, Tracked(slot.right.borrow_mut()), &mut result, &mut code); assert(slot.right@ == was); r }\n"),
    ("velc-base", "caller.rs", "set", "        requires i < old(self).all().len(),\n", "        requires i <= old(self).all().len(),\n"),
    ("velc-base", "caller.rs", "skip", "        requires old(self).rest().len() > 0,\n", ""),
    ("velc-base", "caller.rs", "at", "requires i < s.len(),", "requires i <= s.len(),"),
    ("velc-base", "caller.rs", "at_mut", "requires i < old(s).len(),", ""),
    # An array without elements as a slice of the C caller.
    ("resolver", "query.rs", "send_from", "if room >= 512 {", "if room >= 0 {"),
    ("iconv", "standalone.rs", "direct_source", "if code as u8==3 &&", "if code as u8==2 &&"),
    ("iconv", "standalone.rs", "direct_source", "from>=32) {Some(from)} else {None}\n}", "from>32) {Some(from)} else {None}\n}"),
    ("iconv", "standalone.rs", "page_char", "if a<128 {a as u16}", "if a<=128 {a as u16}"),
    ("iconv", "standalone.rs", "single_byte", "a<128) {a as u16}", "a<=128) {a as u16}"),
    ("iconv", "standalone.rs", "single_byte", "c==0 && a!=0", "c==0"),
    ("iconv", "standalone.rs", "direct", "left-1,room-n", "left,room-n"),
    ("iconv", "standalone.rs", "direct", "left-1,room-n", "left-1,room"),
    ("iconv", "standalone.rs", "direct", "if n>room", "if n>=room"),
    ("iconv", "name_proof.rs", "fuzzy", "if j==len{return i==s.len();}", "if j==len{return true;}"),
    ("iconv", "name_proof.rs", "alias", "Some(a)=>row.0[0]==a", "Some(a)=>row.0[0]!=a"),
    ("iconv", "name_proof.rs", "canonical", "        Some(row.2)", "        Some(row.2 ^ 1)"),
    ("iconv", "cells.rs", "grid", "a-low<rows && b-low<columns {", "a-low<=rows && b-low<columns {"),
    ("iconv", "cells.rs", "sjis_cell", "if b<127 {b-64}", "if b<=158 {b-64}"),
    ("iconv", "cells.rs", "sjis_bytes", "if row<62 {129}", "if row<84 {129}"),
    ("iconv", "cells.rs", "big5_column", "(b-0x62)", "(b-0x61)"),
    ("iconv", "cells.rs", "hkscs_cell", "a==0xff", "a==0"),
    ("iconv", "cells.rs", "gb_column", "b==0xff", "b==0"),
    ("iconv", "cells.rs", "gb_linear", "if n<39420 {", "if n<39421 {"),
    # The dynamic linker: numbers of a file that nobody has checked.
    ("ldso", "records.rs", "search", "if k == key {", "if k == key && value != 0 {"),
    ("ldso", "records.rs", "read", "values[key] = value;", "if values[key] == 0 { values[key] = value; }"),
    ("ldso", "records.rs", "header", "self.from + i * self.step", "self.from + i * HEADER"),
    ("ldso", "shelf.rs", "fresh", "if at.addr() == 0 { Self::none() } else {", "if room == 0 { Self::none() } else {"),
    ("ldso", "records.rs", None, "len - last < HEADER", "len - last < 32"),
    ("ldso", "records.rs", None, "if last > len ||", "if"),
    ("ldso", "records.rs", None, "(count - 1).checked_mul(step)", "(count - 1).checked_mul(1)"),
    ("ldso", "records.rs", None, "if self.left > 0 { self.next += self.step; }", "self.next += self.step;"),
    ("ldso", "records.rs", None, "if key == 0 { return None; }", ""),
    ("ldso", "records.rs", None, "let word = get(self.at, self.n - 1,", "let word = get(self.at, self.n,"),
    ("ldso", "records.rs", None, "if self.i >= self.n { return None; }\n        let word = get(self.at, self.i,",
     "if self.i > self.n { return None; }\n        let word = get(self.at, self.i,"),
    ("ldso", "records.rs", "assign", "2 * i + 1, value", "2 * i, value"),
    ("ldso", "records.rs", "auxiliary", "Tracked(row)) + 2;", "Tracked(row)) + 3;"),
    ("ldso", "records.rs", None, "if key < N {\n                values[key]", "if key <= N {\n                values[key]"),
    ("ldso", "mapping.rs", "segment", "if p.vaddr < low || p.memsz > usize::MAX - p.vaddr { return None; }", "if p.vaddr < low { return None; }"),
    ("ldso", "mapping.rs", "segment", "if p.vaddr < low || p.memsz", "if p.memsz"),
    ("ldso", "mapping.rs", "segment", "if at > room || len > room - at { return None; }", "if at > room { return None; }"),
    ("ldso", "mapping.rs", "segment", "zeros: whole - data", "zeros: whole - data + 1"),
    ("ldso", "mapping.rs", "segment", "extra: stop - whole })", "extra: stop - start })"),
    ("ldso", "mapping.rs", "segment", "zero: data - low", "zero: data - start"),
    ("ldso", "mapping.rs", "map", "if table.len() != size { return Err(ENOEXEC); }", ""),
    ("ldso", "mapping.rs", "map", "if size > HEAD - FILE {", "if size > HEAD {"),
    ("ldso", "mapping.rs", "fill", "replace(at + part.at, part.len,", "replace(at + part.zero, part.len,"),
    ("ldso", "mapping.rs", "fill", "clear(at + part.zero, part.zeros,", "clear(at + part.more, part.zeros,"),
    ("ldso", "mapping.rs", "fill", "part.extra != 0\n", "part.extra == 0\n"),
    ("ldso", "mapping.rs", "fill", "s.tls_files > s.tls_size || ", ""),
    ("ldso", "mapping.rs", "fill", " || !inside(s.tls.wrapping_sub(low), s.tls_files, len)", ""),
    ("ldso", "mapping.rs", "fill", "p.vaddr.wrapping_sub(low).wrapping_add(phoff - p.offset), count,",
     "p.vaddr.wrapping_sub(low).wrapping_add(phoff - p.offset), 1,"),
    ("ldso", "mapping.rs", "place", "unmap(at, len, space)", "unmap(low, len, space)"),
    ("ldso", "mapping.rs", "inside", "at <= len && n <= len - at", "n <= len"),
    ("ldso", "mapping.rs", None, "(count - 1) * step + HEADER", "(count - 1) * step"),
    ("ldso", "mapping.rs", "dynamic", "while inside(i, 8, len)", "while inside(i, 0, len)"),
    ("ldso", "mapping.rs", "contents", "done += n as usize;", "done += out.len();"),
    ("ldso", "mapping.rs", "protection", "(flags & 1) << 2;\n    assert", "(flags & 2) << 2;\n    assert"),
    ("ldso", "tables.rs", "eligible", "&image.versym)) < 0 {", "&image.versym)) > 0 {"),
    ("ldso", "tables.rs", "by_sysv", "if t.hash.addr() == 0 { return 0; }", ""),
    ("ldso", "tables.rs", "by_sysv", "2 + count as usize + i,", "3 + count as usize + i,"),
    ("ldso", "tables.rs", "by_gnu", "if start == 0 { return 0; }", ""),
    ("ldso", "tables.rs", "by_gnu", "if other & 1 != 0 { return 0; }", ""),
    ("ldso", "tables.rs", "by_gnu", "&& eligible(", "|| eligible("),
    ("ldso", "tables.rs", "by_gnu", "(h / 64) & (words - 1)", "h & (words - 1) + 1"),
    ("ldso", "tables.rs", "symbol_count", "if last == 0 { return 0; }", ""),
    ("ldso", "tables.rs", "symbol_count", "last as usize + 1", "last as usize + 2"),
    ("ldso", "tables.rs", "nearest", "here <= at && ", ""),
    ("ldso", "tables.rs", "equals", "same(self.at, 0, self.n, self.row, other.at,", "same(self.at, 0, self.n, self.row, self.at,"),
    ("ldso", "tables.rs", "find", "let name = wanted.text.at;", "let name = t.strings;"),
    ("ldso", "tables.rs", "nearest", "s.value != 0 && here", "here"),
    ("ldso", "tables.rs", "find", "s.value == 0 && !tls || !s.visible()", "s.value == 0 && !tls"),
    ("ldso", "tables.rs", "find", "s.shndx == 0 && (defined || tls) ||", ""),
    ("ldso", "tables.rs", "find", "if i == 0 { return ptr::null(); }", ""),
    ("ldso", "tables.rs", "visible", "0x67u32 >> kind) & 1 != 0 && (", "0xe7u32 >> kind) & 1 != 0 && ("),
    ("ldso", "tables.rs", "stem", "if k < 2 ||", "if"),
    ("ldso", "tables.rs", "without64", "if i == k && at", "if at"),
    ("ldso", "memory.rs", None, "if x == 0 {", "if x == 0 || i == 64 {"),
    # Another base than that of the object, and a relocation done twice or not at all.
    ("ldso", "relr.rs", "packed", "    let n = bytes / 8;", "    let base = base.wrapping_add(4096);\n    let n = bytes / 8;"),
    ("ldso", "relr.rs", "relative", "base.wrapping_add(offset), base.wrapping_add(addend)", "base.wrapping_add(4096).wrapping_add(offset), base.wrapping_add(4096).wrapping_add(addend)"),
    ("ldso", "relr.rs", "packed", "unsafe { adjust(place, base, Ghost(table), Ghost(n as int), Tracked(&mut work)) };", "unsafe { adjust(place, base, Ghost(table), Ghost(n as int), Tracked(&mut work)) };\n            unsafe { adjust(place, base, Ghost(table), Ghost(n as int), Tracked(&mut work)) };"),
    ("ldso", "relr.rs", "packed", "unsafe { adjust(place, base, Ghost(table), Ghost(n as int), Tracked(&mut work)) };", ""),
    ("ldso", "relr.rs", "relative", "unsafe { settle(base.wrapping_add(offset), base.wrapping_add(addend), Ghost(table), Ghost(cells), Tracked(&mut work)) };", "unsafe { settle(base.wrapping_add(offset), base.wrapping_add(addend), Ghost(table), Ghost(cells), Tracked(&mut work)) };\n            unsafe { settle(base.wrapping_add(offset), base.wrapping_add(addend), Ghost(table), Ghost(cells), Tracked(&mut work)) };"),
    ("ldso", "relr.rs", "relative", "unsafe { settle(base.wrapping_add(offset), base.wrapping_add(addend), Ghost(table), Ghost(cells), Tracked(&mut work)) };", ""),
    ("ldso", "relr.rs", "packed", "place = place.wrapping_add(504);", "place = place.wrapping_add(512);"),
    ("ldso", "relr.rs", "packed", "(word >> (b + 1)) & 1", "(word >> b) & 1"),
    ("ldso", "relr.rs", "packed", "place = place.wrapping_add(8);", ""),
    ("ldso", "relr.rs", "relative", "if info as u32 == RELATIVE {", "if info != 0 {"),
    ("ldso", "relr.rs", "relative", "let n = bytes / 24;", "let n = bytes / 8;"),
    # What a relocation stores: type, place, width and value.
    ("ldso", "stores.rs", "fill", "self.module, Ghost(n)", "self.value.wrapping_add(self.addend), Ghost(n)"),
    ("ldso", "stores.rs", "fill", "ABS64 | GLOB_DAT | JUMP_SLOT => {", "ABS64 | GLOB_DAT | RELATIVE => {"),
    ("ldso", "stores.rs", "fill", "ABS64 | GLOB_DAT | JUMP_SLOT => {", "ABS64 | JUMP_SLOT => {"),
    ("ldso", "stores.rs", "fill", "store(at, 0, self.address.wrapping_add(self.addend)", "store(at, 0, self.address"),
    ("ldso", "stores.rs", "fill", "self.base.wrapping_add(self.addend)", "self.base"),
    ("ldso", "stores.rs", "fill", "self.base.wrapping_add(self.addend)", "self.address.wrapping_add(self.addend)"),
    ("ldso", "stores.rs", "fill", "at, 0, self.value.wrapping_add(self.addend)", "at, 0, self.value"),
    ("ldso", "stores.rs", "fill", ".wrapping_add(self.block).wrapping_add(self.addend)", ".wrapping_add(self.block)"),
    ("ldso", "stores.rs", "fill", "self.value.wrapping_add(self.block)", "self.address.wrapping_add(self.block)"),
    ("ldso", "stores.rs", "fill", "self.block.wrapping_add(self.in_block())", "self.in_block()"),
    ("ldso", "stores.rs", "fill", "if self.late { return Left::Static; }", ""),
    ("ldso", "stores.rs", "duplicate", "copy(from, at, n,", "copy(from, at, n - 1,"),
    ("ldso", "stores.rs", "fill", "at, 0, self.module,", "at, 4, self.module,"),
    ("ldso", "stores.rs", "pair", "at, 8, argument,", "at, 0, argument,"),
    ("ldso", "stores.rs", "pair", "at, 8, argument,", "at, 12, argument,"),
    ("ldso", "stores.rs", "pair", "at, 0, resolver,", "at, 0, argument,"),
    ("ldso", "stores.rs", "resolve_later", "if self.kind != TLSDESC { return; }", ""),
    ("ldso", "stores.rs", "in_block", "{\n        self.addend.wrapping_add(self.value)", "{\n        self.value"),
    ("ldso", "stores.rs", "stored", "load(at, 8,", "load(at, 0,"),
    # Nothing to copy from, or from the copy itself, and a type that nobody knows.
    ("ldso", "stores.rs", "apply", "self.address == 0 || !apart", "!apart"),
    ("ldso", "stores.rs", "apply", " || !apart(self.address, to, n)", ""),
    ("ldso", "stores.rs", "apply", "n == 0 || self.address == to", "n == 0"),
    ("ldso", "stores.rs", "stored", "            _ => 0,\n", "            _ => load(at, 0, Ghost(n), Tracked(row)),\n"),
    ("ldso", "stores.rs", "slot", "8 * nth", "16 * nth"),
    ("ldso", "stores.rs", "slot", "nth < INLINE", "nth <= INLINE"),
    ("ldso", "stores.rs", "addend", "Some(a) => a,", "Some(a) => a.wrapping_add(base),"),
    ("ldso", "shelf.rs", "set", "if i >= self.room { return false; }", "if i > self.room { return false; }"),
    ("ldso", "shelf.rs", "push", "if i >= self.room { return false; }", ""),
    ("ldso", "shelf.rs", "push", "self.used = i + 1;", "self.used = i + 2;"),
    ("ldso", "shelf.rs", "item", "if i >= self.used { return None; }", "if i >= self.room { return None; }"),
    ("ldso", "paths.rs", "at", "if needle.len() > text.len() - i { return false; }", ""),
    ("ldso", "paths.rs", "expand", "i += n;", "i += 1;"),
    ("ldso", "paths.rs", "tokens", "if token(text, i) == 0 { return None; }", ""),
    ("ldso", "paths.rs", "last_slash", "let mut i = text.len();", "let mut i = text.len() / 2;"),
    ("ldso", "paths.rs", "join", "|| name.len() >= room - dir.len() - 1", "|| name.len() > room - dir.len() - 1"),
    ("ldso", "paths.rs", "join", "dir.len() >= room || ", ""),
    ("ldso", "paths.rs", "join", "    copy(out, n, &zero);\n", ""),
    ("ldso", "paths.rs", "join", "copy(out, dir.len(), &slash);", "copy(out, from, &slash);"),
    ("ldso", "paths.rs", "copy", "out[at + i] = from[i];", "out[i] = from[i];"),
    ("ldso", "paths.rs", "new", " && bytes[n] == 0", ""),
    ("ldso", "shelf.rs", "free", "if self.own {", "if self.room != 0 {"),
    ("ldso", "mapping.rs", "foreign", "own: false", "own: true"),
    ("ldso", "mapping.rs", "give_back", "unmap(now.at, now.len,", "unmap(now.at, now.len + 1,"),
    ("ldso", "mapping.rs", "place", "Ok(m) => Ok((m, Range { at, len,", "Ok(m) => Ok((m, Range { at: low, len,"),
    ("ldso", "records.rs", "argument", "if i >= get(self.stack, 0,", "if i > 2 + get(self.stack, 0,"),
    ("ldso", "records.rs", "skip", "if k > count { count } else { k }", "k"),
    ("ldso", "records.rs", "shorten", "count - k,", "count,"),
    ("ldso", "plan.rs", "tls_below", "if have >= a - at { have - (a - at) } else { have + at }", "if have >= at { have - at } else { have }"),
    ("ldso", "plan.rs", "tls_below", "if size > usize::MAX - used { return None; }", ""),
    ("ldso", "plan.rs", "tls_below", "if least > usize::MAX - pad { return None; }", ""),
    ("ldso", "plan.rs", "tls_below", "Some((0usize.wrapping_sub(end), end))", "Some((0usize.wrapping_sub(least), end))"),
    ("ldso", "tables.rs", "own", "self.other & 3 == 3 && self.shndx", "self.other & 3 != 3 && self.shndx"),
    ("ldso", "tables.rs", "own", "protected && self.kind()", "self.kind()"),
    ("ldso", "tables.rs", "own", "self.bind() == 0 ||", "self.bind() == 1 ||"),
    ("core", STRING + "wide.rs", "wcsnlen", "length(s, n, Tracked(words)", "length(ptr(s, 1), n, Tracked(words)"),
    ("core", STRING + "wide.rs", "wcsrchr", "find::<true>(s, c, Tracked(ma)", "find::<true>(ptr(s, 1), c, Tracked(ma)"),
]
# Code that only exists on x86-64.
ROWS += [
    ("core", MEM + "compare.rs", "skip_absent", "p += 16;", "p += 32;"),
    # A block behind the first equal byte may belong to nobody.
    ("core", MEM + "compare.rs", "skip_absent", "if p < whole { return p; }", ""),
    ("core", MEM + "compare.rs", "absent_in_block", "if r < c.n - p { r } else { c.n - p }", "r"),
    ("core", MEM + "compare.rs", "absent_in_block", "first_byte_from(mask, left)", "first_lane(mask)"),
    ("core", MEM + "compare.rs", "absent16", "key_marks(c, p, 0, byte)", "key_marks(c, p + 1, 0, byte)"),
    ("core", MEM + "compare.rs", "skip_absent", "if r < 16 { return p + r; }", ""),
    ("core", STRING + "length.rs", "quiet_in_block", "if r < n - i { r } else { n - i }", "r"),
    ("core", STRING + "length.rs", "quiet_in_block", "first_byte_from(mask, left)", "first_byte_from(mask, 0)"),
    ("core", STRING + "length.rs", "skip_quiet", "i += 16;", "i += 17;"),
    ("core", STRING + "length.rs", "skip_quiet", "if first < whole { return from + first; }", ""),
]
X86_64_ROWS = [
    ("core", STRING + "length.rs", "quiet_marks", "borrowed_key_mask::<true>(block, key,",
     "borrowed_key_mask::<true>(block.with_addr(block.addr() | 1), key,"),
    X86_RECORD_HEAD,
    ("strtod", "hex.rs", "head_digit", "{ x*16+d }", "{ x*15+d }"),
    ("strtod", "hex.rs", "push_exp", "{ 10*e+d as i64 }", "{ 9*e+d as i64 }"),
    ("strtod", "hex.rs", "stage_scale", "let e=exponent+4*p-32;", "let e=exponent+4*p-31;"),
    ("strtod", "hex.rs", "tail_slots", "else if digits>=17 {9} else {(digits-8) as u32}",
     "else if digits>=17 {8} else {(digits-8) as u32}"),
    # The binary80 ring is compiled only on default x86-64. The shared
    # arithmetic in limbs.rs still gets its controls on both targets.
    ("strtod", "ring_words.rs", "merge_tail", "let r=a|b;", "let r=a|(b&1);"),
    ("strtod", "ring_words.rs", "push", "let v = merge_tail(a, 1);", "let v = a;"),
    ("strtod", "ring_words.rs", "mul29", "store(words, head, k, next.0);", "store(words, head, k, next.1);"),
    ("strtod", "ring_words.rs", "div_pass", "carry = next.1;", "carry = 0;"),
    ("strtod", "ring_words.rs", "drop_low", "let v = merge_tail(a, b);", "let v = a;"),
    ("strtod", "ring_words.rs", "carry_merges", "len == LIMBS-1 && carry != 0\n}", "len == LIMBS-2 && carry != 0\n}"),
    ("strtod", "ring_words.rs", "carry_merges", "len == LIMBS-1 && carry != 0\n}", "len == LIMBS-1\n}"),
    ("strtod", "ring_words.rs", "trim_low_zeros", "while n > 1 && prefix_cell", "while n > 2 && prefix_cell"),
    ("strtod", "ring_words.rs", "pack80", "nz = 9*full + partial as usize + if full == CAP { 0 } else { 1 };", "nz = 9*full + partial as usize;"),
    ("strtod", "ring_words.rs", "decimal_shift", "2 => (10_000_000, 100),", "2 => (100, 10_000_000),"),
    ("strtod", "ring_words.rs", "scale_up", "s.point += 9;", "s.point += 0;"),
    ("strtod", "ring_words.rs", "scale_down", "s.point -= 9;", "s.point += 9;"),
    ("strtod", "ring_words.rs", "cut80", "t == 500_000_000 && !more", "t == 500_000_000"),
    ("strtod", "ring_words.rs", "cut80", "cells: [a, b, c]", "cells: [a, c, b]"),
    ("strtod", "ring_words.rs", "short_operand", "if point<9 {(power,1)}", "if point<9 {(power,2)}"),
    ("strtod", "ring_words.rs", "prepacked_short80", "if cell!=0", "if cell==0"),
    ("strtod", "ring_words.rs", "prepacked_short80", "if point<9 {factor} else {10}", "if point<9 {factor} else {1}"),
    ("core", STRING + "verified_find.rs", "right", "agree(hay,pos+j,needle,j,m-j,", "agree(hay,pos+j,needle,j,m-j-1,"),
    ("core", STRING + "verified_find.rs", "left", "let all=run.value==k-memo;", "let all=run.value<=k-memo;"),
    ("core", STRING + "verified_find.rs", "plan_step", "if run.value==w.k {", "if run.value<=w.k {"),
    ("core", STRING + "verified_scan.rs", "scan_reject", "c as core::ffi::c_int,", "(c ^ 1) as core::ffi::c_int,"),
    ("core", STRING + "verified_scan.rs", "scan_reject", "(unsafe { observe(set, 1, Tracked(mw), Ghost(values)) }) == 0", "true"),
    ("core", STRING + "verified_scan.rs", "scan_set", "bits.record(0);", "bits.record(1);"),
    ("core", STRING + "verified_find.rs", "first_start", "if binary { n } else { usize::MAX }", "if binary { usize::MAX } else { n }"),
    ("core", STRING + "verified_find.rs", "matches", "if binary && pos>n-m", "if binary && pos>=n-m"),
    ("core", STRING + "wide.rs", "wcslen", "forward::<4>(s,0,Tracked(ma)", "forward::<4>(s,1,Tracked(ma)"),
    ("core", STRING + "wide.rs", "find", "forward::<3>(p,key,Tracked(ma)", "forward::<3>(p,0,Tracked(ma)"),
    ("core", STRING + "verified_scan.rs", "find_last/2", "if r == 16 {", "if r >= 15 {"),
    ("core", STRING + "verified_scan.rs", "find_last/2", "if c == 0 {", "if c == 1 {"),
    ("core", STRING + "verified_scan.rs", "find_last/2", "wrapping_add(i) % 16 == 0", "wrapping_add(i) % 16 <= 1"),
    ("stdio", "float_fmt.rs", "render80_into", "let frac=(packed&0xffff_ffff_ffff_ffff)", "let frac=(packed&0x0fff_ffff_ffff_ffff)"),
    ("core", STRING + "verified_copy.rs", "copy_string", "if i < first { return i; }", "if i <= first { return i; }"),
    ("core", STRING + "verified_copy.rs", "copy_string", "Ghost(src)) } == 16 {", "Ghost(src)) } >= 15 {"),
    ("core", STRING + "verified_copy.rs", "copy_string", "if r == 16 {", "if r >= 15 {"),
    ("core", STRING + "verified_copy.rs", "copy_string", "wrapping_add(i) % 16 == 0", "wrapping_add(i) % 16 <= 1"),
    ("core", STRING + "verified_copy.rs", "copy_block", "store(d, i + j, bytes[j]", "store(d, i + j, bytes[0]"),
    ("core", "velc-ffi/src/lanes_x86_64.rs", "first_byte_from", "(mask & 0xffff) >> left", "(mask & 0xffff) >> 0"),
    ("core", "velc-ffi/src/lanes_x86_64.rs", "first_byte_from", "(mask & 0xffff) >> left", "(mask & 0x7fff) >> left"),
    ("core", STRING + "verified_scan.rs", "find_first", "&& use_end { return Some(i); }", "{ return Some(i); }"),
    ("core", STRING + "verified_scan.rs", "compare", "if p != q || p == 0 {", "if p == 0 {"),
    ("core", STRING + "verified_scan.rs", "skip_equal", "if n == 0 || left != b.addr() % 16", "if n == 0"),
    ("core", STRING + "length.rs", "length", '"x86_64") { return i; }', '"x86_64") { return 0; }'),
    ("core", MEM + "compare.rs", "first_byte", '"x86_64") { return i; }', '"x86_64") { return c.n; }'),
    ("core", STRING + "verified_scan.rs", "skip_equal", "first_byte_from(mask, left)", "first_byte_from(mask, 0)"),
    ("velc-math", "trig80.rs", "tan_odd80", "    (n as u32)&1", "    ((n as u32)>>1)&1"),
    ("velc-math", "log80.rs", "small_log1p", "let r=(high & 0x7fff_ffff)<=0x3ffd_9400;", "let r=(high & 0x7fff_ffff)<=0x3ffd_9300;"),
    ("velc-math", "cbrt80.rs", "cube_plan", "let q=shifted/3;", "let q=shifted/2;"),
    ("velc-math", "exp80.rs", "exp_route", "if e<0x3fdf {0}", "if e<0x3ef0 {0}"),
    ("velc-math", "hyper80.rs", "tanh_route", "w>0x8c9f53d5 {if e>=0x4004 {3}", "w>=0x8c9f53d5 {if e>=0x4004 {3}"),
    ("velc-math", "fma80.rs", "fma80_spread", ".wrapping_sub(ez)", ".wrapping_add(ez)"),
    ("velc-math", "rem80.rs", "quotient_magnitude", "let q=((status>>9)&1)", "let q=((status>>14)&1)"),
    ("velc-math", "select80.rs", "route", "if (xs>>15==0)==(k==1) {1}else{2}", "if (xs>>15==0)==(k==1) {2}else{1}"),
    ("velc-math", "logb80.rs", "exponent80", "let out=p as i32-16445;", "let out=p as i32-16444;"),
    ("velc-math", "decomp80.rs", "frexp_plan", "let s=(se&0x8000)|0x3ffe;", "let s=(se&0x8000)|0x3fff;"),
    # The check of the segments refuses pages of no size, before anything is mapped.
    ("ldso", "audit.rs", "fits", "    if page == 0 { return false; }\n", ""),
    ("strtod", "decimal_workspace.rs", "floor_order", "q==cut && !above {0}", "q==cut {0}"),
    ("strtod", "lib.rs", "low_bit", "64*(i as u32)+word.trailing_zeros()", "word.trailing_zeros()"),
    ("strtod", "lib.rs", "hex_word", "word*16+digit as u64", "word*15+digit as u64"),
    ("strtod", "lib.rs", "divide_pair", "divide_digit(mid,low,d)", "divide_digit(0,low,d)"),
    ("strtod", "lib.rs", "divide_small_words", "let (q,r)=divide_pair(high,low,d);", "let (q,r)=divide_pair(0,low,d);"),
    ("strtod", "lib.rs", "scale_coefficient", "(head,shift+skipped as u32,sticky)", "(head,shift,sticky)"),
    ("strtod", "lib.rs", "scale_coefficient", "let sticky=more || (i!=0 && cut_words(d,skipped).1);", "let sticky=more;"),
    ("strtod", "lib.rs", "scale_window", "(w,shift,more)\n}", "(w,shift,false)\n}"),
    ("strtod", "scaled.rs", "normal_bits", "((e+1023) as u64)", "((e+1022) as u64)"),
    ("strtod", "lib.rs", "strict_exp", "{strict&&marker==next}", "{false}"),
    ("strtod", "lib.rs", "strict_exp", "{strict&&marker==next}", "{marker==next}"),
    # One rounding of a hexadecimal long double: the tail is a bit below the integer part.
    ("core", MEM + "compare.rs", "read_mask64/2", "let r = !((lo as u64) | ((hi as u64) << 32));",
     "let r = !((hi as u64) | ((lo as u64) << 32));"),
    ("core", MEM + "compare.rs", "read_mask64/2", "joined(m0, m1, m2, m3)", "joined(m1, m0, m2, m3)"),
    # An instruction that the processor or the kernel does not have.
    ("core", MEM + "lib.rs", "detect", "identify(0).0 >= 7 && ", ""),
    ("core", MEM + "lib.rs", "detect", " && identify(1).2 & 0x1c00_0000 == 0x1c00_0000", ""),
    ("core", MEM + "lib.rs", "detect", "xcr0 & 6 == 6 && ", ""),
    ("core", MEM + "lib.rs", "detect", "flags & 0x4001_0000 == 0x4001_0000", "flags & 0x4001_0000 != 0"),
    ("execpath", "variadic.rs", "lane/1", "(false,n-4)", "(false,n-3)"),
    ("posix", "posix.rs", "normalize_stat/2", "reserved:[0;3],..s", "reserved:[0;3],ino:0,..s"),
    ("stdio", "float80_decimal.rs", "has_seed_tail/1", "{ sig&0x7_ffff_ffff!=0 }", "{ sig&0x3_ffff_ffff!=0 }"),
    ("ldso", "machine_x86_64.rs", "const", "pub const DTPMOD: u32 = 16;", "pub const DTPMOD: u32 = 17;"),
    ("ldso", "machine_x86_64.rs", "const", "pub const TLSDESC: u32 = 36;", "pub const TLSDESC: u32 = 18;"),
    ("ldso", "machine_x86_64.rs", "const", "PC32: Option<u32> = Some(2);", "PC32: Option<u32> = Some(4);"),
    ("ldso", "machine_x86_64.rs", "const", "FIRST_SLOT: usize = 2368 + 8;", "FIRST_SLOT: usize = 2368;"),
    ("ldso", "stores.rs", "fill", ".wrapping_sub(here) as u32", " as u32"),
    ("ldso", "stores.rs", "store_half", "put(p, 1, (v >> 8) as u8", "put(p, 1, (v >> 16) as u8"),
    ("ldso", "stores.rs", "store", "put(p, i + 1, (v >> 8) as u8", "put(p, i + 1, (v >> 16) as u8"),
    ("ldso", "stores.rs", "store", "put(p, i + 7, (v >> 56) as u8", "put(p, i + 8, (v >> 56) as u8"),
    ("ldso", "stores.rs", "copy", "while i < n\n", "while i <= n\n"),
    ("ldso", "stores.rs", "copy", "get(from, i, Ghost", "get(from, 0, Ghost"),
    ("ldso", "memory.rs", "load", "get(at, i + 7, Ghost", "get(at, i + 8, Ghost"),
    ("ldso", "memory.rs", "load_half", "get(at, i + 3, Ghost", "get(at, i + 2, Ghost"),
    ("ldso", "records.rs", "read_header", "vaddr: load(at, i + 16,", "vaddr: load(at, i + 24,"),
    ("ldso", "records.rs", "read_header", "align: load(at, i + 48,", "align: load(at, i + 56,"),
    ("ldso", "mapping.rs", "file_header", "phentsize: short(b, 54)", "phentsize: short(b, 52)"),
    ("ldso", "mapping.rs", "long", "half(b, i + 4)", "half(b, i)"),
    # What a damaged file could make of the dynamic linker.
    ("ldso", "audit.rs", "targets", "(if addends { 24 } else { 16 }) != 0", "(if addends { 8 } else { 16 }) != 0"),
    ("ldso", "audit.rs", "targets", "sym.shndx == 0 && sym.bind() == 0", "sym.shndx == 0 && sym.bind() == 1"),
    ("ldso", "audit.rs", "targets", "base.wrapping_add(sym.value) != to", "base.wrapping_add(sym.value) != offset"),
    ("ldso", "audit.rs", "targets", "|| kind == JUMP_SLOT) && more", "|| kind == ABS64) && more"),
    ("ldso", "audit.rs", None, "if at >= self.lo && at <= self.hi && n <= self.hi - at {", "if at >= self.lo && at <= self.hi {"),
    ("ldso", "audit.rs", "search", "s.flags & 4 == 0 || ", ""),
    ("ldso", "audit.rs", "search", " || n > s.there - at", ""),
    ("ldso", "audit.rs", "search", "self.hi = s.there;", "self.hi = s.end;"),
    ("ldso", "audit.rs", "search", "self.write = self.opened || s.flags & 2 != 0;", "self.write = true;"),
    # The segments are those of the headers of this object, also where the file and the
    # memory differ in the page.
    ("ldso", "audit.rs", "collect", "p.kind != PT_LOAD || p.memsz", "p.memsz"),
    ("ldso", "audit.rs", "collect", "if lo < least || ", "if "),
    ("ldso", "audit.rs", "collect", "least: usize = 1;", "least: usize = 0;"),
    ("ldso", "audit.rs", "collect", "there: lo + extent_of(&p)", "there: lo + p.memsz"),
    ("ldso", "audit.rs", "locate", "if s.lo <= at { lo = mid + 1; }", "if s.lo < at { lo = mid + 1; }"),
    ("ldso", "audit.rs", "covers/1", " && n <= s.there - at", ""),
    ("ldso", "audit.rs", "fits", "p.vaddr % page != p.offset % page || ", ""),
    ("ldso", "audit.rs", "fits", " || used > size - p.offset", ""),
    ("ldso", "audit.rs", "fits", "p.vaddr % page != 0 && p.offset >= size", "p.vaddr % page != 0 && p.offset > size"),
    ("ldso", "audit.rs", "fits", "if start < end { return false; }", ""),
    ("ldso", "audit.rs", "admits", "memory(m.base, table, m.opened,", "memory(m.base, table, true,"),
    ("ldso", "audit.rs", "usable_program", "if !fits(table, size, page) || ", "if "),
    ("ldso", "audit.rs", "takes", "&& self.write &&", "&&"),
    ("ldso", "audit.rs", "cells", "p.addr() % align != 0 || ", ""),
    ("ldso", "audit.rs", "extent_of", "{ p.memsz } else { p.filesz }", "{ p.filesz } else { p.memsz }"),
    ("ldso", "audit.rs", "add", "self.n += 1;", ""),
    ("ldso", "audit.rs", "spares", "hi > at {", "hi > at + n {"),
    ("ldso", "audit.rs", "chain", "if i >= m || left == 0 {", "if left == 0 {"),
    ("ldso", "audit.rs", "chain", "if i >= m || left == 0 {", "if i >= m {"),
    ("ldso", "audit.rs", "sysv", "{ 3 } else { 2 + n + m }", "{ 3 } else { 2 + n }"),
    ("ldso", "audit.rs", "sysv", "if n == 0 { 1 } else { n }", "n"),
    ("ldso", "audit.rs", "sysv", "left = chain(p, start, n, m, left, Ghost(cells as int), row)?;", ""),
    ("ldso", "audit.rs", "gnu", "words == 0 || ", ""),
    ("ldso", "audit.rs", "gnu", " || table + n > cells", ""),
    ("ldso", "audit.rs", "gnu", "if start != 0 && start < first { return None; }", ""),
    ("ldso", "audit.rs", "gnu", "if at >= cells { return None; }", ""),
    ("ldso", "audit.rs", "gnu", "& 1 != 0 { break; }", "& 2 != 0 { break; }"),
    ("ldso", "audit.rs", "gnu", "count: last as usize + 1", "count: last as usize"),
    ("ldso", "audit.rs", "width_of", "TLSDESC => Some(16)", "TLSDESC => Some(8)"),
    ("ldso", "audit.rs", "width_of", "size.unwrap_or(0)", "size.unwrap_or(8)"),
    ("ldso", "audit.rs", "width_of", "JUMP_SLOT | RELATIVE | DTPMOD", "JUMP_SLOT | DTPMOD"),
    ("ldso", "audit.rs", "targets", "if index >= count { return false; }", ""),
    ("ldso", "audit.rs", "targets", "!o.takes(to, room) || ", ""),
    ("ldso", "audit.rs", "targets", " || !guards.spares(to, room)", ""),
    ("ldso", "audit.rs", "width_of", "Some(k) if k == kind => Some(4),\n            _ => None,", "_ => Some(4),"),
    ("ldso", "audit.rs", "targets", "        if kind == 0 { continue; }\n", "        if kind != 0 { continue; }\n"),
    ("ldso", "audit.rs", "packed", "!o.takes(place, 8) || ", ""),
    ("ldso", "audit.rs", "packed", "!o.takes(to, 8) || ", ""),
    ("ldso", "audit.rs", "packed", " || !guards.spares(place, 8)", ""),
    ("ldso", "audit.rs", "packed", "wrapping_add(504)", "wrapping_add(512)"),
    ("ldso", "audit.rs", "tables", "s.strings - 1, Ghost", "0, Ghost"),
    ("ldso", "audit.rs", "tables", "name as usize >= s.strings { return None; }", "name as usize > s.strings { return None; }"),
    ("ldso", "audit.rs", "section", "if cells - i < 2 { return None; }", ""),
    ("ldso", "audit.rs", "object", "known.count.checked_mul(24)", "known.count.checked_mul(16)"),
    ("ldso", "audit.rs", "object", "known.count * 2", "known.count"),
    ("ldso", "audit.rs", "object", "\n        || !guard(o, &mut guards, s.packed.0, s.packed.1)", ""),
    ("ldso", "audit.rs", "object", "if !packed(o, s.packed, &guards) { return false; }", ""),
    ("ldso", "audit.rs", "object", "if !targets(o, s.relocations[i], t.syms, known.count, known.symbols, &guards) { return false; }", ""),
    ("ldso", "audit.rs", "object", "!guard(o, &mut guards, s.headers.0, s.headers.1) || ", ""),
    # The result is about the section and the tables that are there.
    ("ldso", "audit.rs", "usable", "if !object(o, &s) { return None; }", ""),
    ("ldso", "audit.rs", "usable", "(x.headers, own)", "(x.headers, 0)"),
    ("ldso", "audit.rs", "usable", "packed: part(base, &v, tag::RELR, tag::RELRSZ, dynv)", "packed: (dynv, 0)"),
    ("ldso", "audit.rs", "usable", "Some(n) => (x.interpreter, n)", "Some(n) => (x.interpreter, n + 1)"),
    ("ldso", "audit.rs", "targets", "let p = exposed::<usize>(at);", "let p = exposed::<usize>(at.wrapping_add(8));"),
    ("ldso", "audit.rs", "packed", "let p = exposed::<usize>(at);", "let p = exposed::<usize>(at.wrapping_add(8));"),
    ("ldso", "audit.rs", "reach", "if end - low < len { Some(end - low) } else { Some(len) }", "Some(end - low)"),
]
# Code that only exists on AArch64.
AARCH64_ROWS = [
    ("core", STRING + "verified_scan.rs", "group_lacks", "arm_key_mask(p, c,", "arm_key_mask(p, c ^ 1,"),
    ("core", STRING + "verified_copy.rs", "put16", "if k == 16 { 16 }", "if k == 16 { 4 }"),
    ("core", STRING + "wide.rs", "zero_marks", "zero_words(block, Ghost(p)",
     "zero_words(block.with_addr(block.addr() | 4), Ghost(p)"),
    ARM_RECORD_HEAD,
    ARM_SUBSTRING_KEYS,
    ("mb", "lib.rs", "three", "if pair&0xc0c0!=0x8080 {return None;}",
     "if pair&0xc0c0!=0x8080 && !(128<=b&&192<=c) {return None;}"),
    ("velc-math", "hyper.rs", "tanh_route", "return if h>c { if h>d {4} else {3} }", "return if h>c { if h>d {4} else {4} }"),
    ("core", MEM + "compare.rs", "first_byte", "if b == byte { return i; }", ""),
    ("stdio", "float128.rs", "render128_into", "    let sig=sig&0x1_ffff_ffff_ffff_ffff_ffff_ffff_ffff;\n", ""),
    ("stdio", "float128.rs", "render128_into", "digits=rounded(digits,shift,out.negative)<<shift;", "digits=rounded(digits,shift,out.negative);"),
    # Here nothing else refuses pages of no size.
    ("ldso", "mapping.rs", "place", " || page == 0", ""),
    # Behind the terminator nothing is read, and no more is given back than was read.
    ("strtod", "numeral.rs", "get", "self.pos+=1;", "self.pos+=2;"),
    ("strtod", "numeral.rs", "get", "let c=self.source.at(self.pos);", "let c=self.source.at(self.pos+1);"),
    ("strtod", "numeral.rs", "unget", "requires 1<=old(self).pos<=", "requires old(self).pos<="),
    ("strtod", "numeral.rs", "next", "if c!=0 {self.at+=1;}", "self.at+=1;"),
    ("strtod", "numeral.rs", "same", "requires letter!=32", "requires true"),
    ("strtod", "numeral.rs", "exponent", "if y<i64::MAX/100 {", "if y<i64::MAX/9 {"),
    ("strtod", "numeral.rs", "exponent", "let Some(d)=dec(c) else {break;};", "let d=(c&7) as u32;"),
    ("strtod", "numeral.rs", "decimal", "used<2*WORD_DIGITS {", "used<2*WORD_DIGITS+1 {"),
    ("strtod", "numeral.rs", "decimal", "while dec(c).is_some()", "while c<=57"),
    ("strtod", "numeral.rs", "decimal", "        f.reject();\n        return Number::Invalid;", "        f.unget();\n        f.unget();\n        return Number::Invalid;"),
    ("strtod", "numeral.rs", "hexadecimal", "if gotrad {f.unget();}", "f.unget();f.unget();"),
    ("strtod", "numeral.rs", "hex", "(c-87) as u32", "(c-86) as u32"),
    ("strtod", "numeral.rs", "spell", "if i==N {return N;}", ""),
    ("strtod", "numeral.rs", "read", "while i>3\n", "while i>0\n"),
    ("strtod", "numeral.rs", "read", "let mut length=1usize;", "let mut length=4usize;"),
    # Two windows of the machine do not copy more than 16 bytes, and a group is only
    # loaded near an element of the array: an array without elements says of no address
    # that it can be loaded.
    ("core", STRING + "verified_copy.rs", None, PUT16, """#[cfg(target_arch = "aarch64")]
unsafe fn twenty(to: *mut u8, from: *const u8, Tracked(md): Tracked<&mut Extent<u8>>, Tracked(ms): Tracked<&Extent<u8>>, Ghost(bytes): Ghost<Seq<u8>>)
    requires old(md).start() == to, ms.shows(from, bytes), bytes.len() == 20, old(md).image().len() == 20
{
    proof { md.bytes_of(); ms.bytes_of(); assert(place(to, 0) == to); assert(place(from as *mut u8, 0) == from as *mut u8); }
    unsafe { put_windows(to, from as *mut u8, 20, 16, Ghost(0), Ghost(to), Ghost(from), Tracked(md), Tracked(ms), Ghost(bytes)) };
}

""" + PUT16),
    ("core", STRING + "verified_scan.rs", None, QUIET, """#[cfg(target_arch = "aarch64")]
unsafe fn nowhere(s: *const u8, Tracked(mv): Tracked<&Extent<u8>>)
    requires mv.start() == s as *mut u8, mv.image().len() == 0, s@.addr == 0x100010
{
    let ghost none = Seq::<u8>::empty();
    proof { mv.bytes_of(); assert(crate::caller::place(s as *mut u8, 0) == s as *mut u8); assert(in_page(0x100001usize)); }
    let _ = unsafe { super::length::quiet_marks::<false>(s, 15, 0, Ghost(s), Ghost(0), Tracked(mv.read(s, none)), Ghost(none)) };
}

""" + QUIET),
    ("core", STRING + "verified_scan.rs", None, QUIET, """#[cfg(target_arch = "aarch64")]
unsafe fn nowhere(s: *const u8, Tracked(mv): Tracked<&Extent<u8>>)
    requires mv.start() == s as *mut u8, mv.image().len() == 0, s@.addr == 0x100010
{
    let ghost none = Seq::<u8>::empty();
    proof { assert(in_page(0x100001usize)); }
    let p = s.with_addr(0x100001);
    let _ = unsafe { stop_marks(p, p, Ghost(s), Ghost(s), Ghost(-15), Tracked(mv), Ghost(none), Tracked(mv), Ghost(none)) };
}

""" + QUIET),
    ("core", STRING + "wide.rs", None, WORDS, """#[cfg(target_arch="aarch64")]
unsafe fn nowhere(s: *const i32, Tracked(mv): Tracked<&Extent<i32>>)
    requires mv.start() == s as *mut i32, mv.image().len() == 0, s@.addr == 0x100004
{
    let _ = unsafe { zero_marks(s.with_addr(0x100000), Ghost(s), Ghost(-1), Tracked(mv), Ghost(Seq::<i32>::empty())) };
}
""" + WORDS),
    ("core", STRING + "wide.rs", "first_tail", "if word==key {",
     "if word==key && i!=end {"),
    ("core", MEM + "compare.rs", "compare_ends", "let p = c.n - w;", "let p = c.n - w + 1;"),
    ("core", MEM + "compare.rs", "compare_ends", "return difference(c, p + i);", "return difference(c, i);"),
    ("core", MEM + "compare.rs", "compare_short", "c.n >= 8 { return compare_ends(c, 8)",
     "c.n >= 8 { return compare_ends(c, 4)"),
    ("core", "velc-ffi/src/lanes.rs", "first_or_end", "/ 4", "/ 8"),
    ("core", MEM + "compare.rs", "skip_absent_back/2", "return i; }", "return i - 16; }"),
    ("core", MEM + "transfer.rs", "small", "n <= 64 { pair(c, 0, n, 32)", "n <= 65 { pair(c, 0, n, 32)"),
    ("core", MEM + "transfer.rs", "small", "n >= 4 { pair(c, 0, n, 4)", "n >= 3 { pair(c, 0, n, 4)"),
    ("core", MEM + "fill.rs", "small", "n >= 8 { pair(c, 0, n, 8, b)", "n >= 8 { pair(c, 0, n, 4, b)"),
    ("core", "velc-ffi/src/lanes.rs", "first_byte", "/ 4", "/ 8"),
    ("core", "velc-ffi/src/lanes.rs", "first_byte_from", "mask >> (4 * left)", "mask >> left"),
    ("core", STRING + "verified_copy.rs", "put16", "k >= 8 { 8 }", "k >= 8 { 2 }"),
    ("core", STRING + "verified_scan.rs", "find_first", "if b == c || (use_end && b == 0)", "if b == c"),
    ("core", STRING + "verified_scan.rs", "skip_equal", "if p != q || p == 0 { return i; }", "if p == 0 { return i; }"),
    ("core", STRING + "verified_scan.rs", "skip_equal", "% 4096 <= 4080 && (b as", "% 4096 <= 4081 && (b as"),
    ("core", STRING + "verified_scan.rs", "find_last/1", "let mut i = end + 1;", "let mut i = end;"),
    ("core", STRING + "verified_scan.rs", "skip_set/2", "accept || count != 1", "accept || count == 0"),
    ("core", STRING + "verified_copy.rs", "skip_copy/2", "put16(d, s, i, 16,", "put16(d, s, i, 15,"),
    ("core", STRING + "verified_copy.rs", "skip_copy/2", "if b == 0 { return i; }", ""),
    ("core", STRING + "verified_find.rs", "skip_starts/2", "m-1,first,last,Tracked(mh)", "m-1,first,first,Tracked(mh)"),
    ("core", STRING + "verified_find.rs", "skip_starts/2", "end-at-m<15 { return (at,seen); }\n        }",
     "end-at-m<13 { return (at,seen); }\n        }"),
    ("core", "velc-ffi/src/lanes.rs", "first_word", "/ 16", "/ 8"),
    ("core", "velc-ffi/src/lanes.rs", "first_word_from", "mask >> (16 * left)", "mask >> (8 * left)"),
    ("core", STRING + "wide.rs", "words_in_block", "let left=(at%16)/4;", "let left=0;"),
    ("core", STRING + "wide.rs", "words_in_block", "if r<n-i{r}else{n-i}", "r"),
    ("core", STRING + "wide.rs", "wcslen", "length(s,usize::MAX,Tracked(ma)", "length(s,0,Tracked(ma)"),
    ("core", STRING + "wide.rs", "skip_words/2", "i+=4;", "i+=5;"),
    ("core", STRING + "wide.rs", "skip_move/2", "while len-i>=4", "while len-i>=3"),
    ("quad", "exact.rs", "shift_jam", "m << (128 - n) != 0;", "m << (127 - n) != 0;"),
    ("quad", "exact.rs", "wide_mul", "a1 * b1 + (mid >> 64) + (mid2 >> 64)", "a1 * b1 + (mid2 >> 64)"),
    ("quad", "exact.rs", "round", "rest == half && kept & 1 != 0", "rest == half"),
    ("quad", "exact.rs", "round", "bits < infinity {", "bits <= infinity {"),
    ("quad", "exact.rs", "round", "let tiny = e < 1;", "let tiny = e < 0;"),
    ("quad", "exact.rs", "round", "else if tiny { UNDERFLOW | INEXACT }", "else if tiny { INEXACT }"),
    ("quad", "exact.rs", "divide", "quotient = 1;", "quotient = 0;"),
    ("quad", "exact.rs", "divide", "digit += 1;", "digit += 2;"),
    ("mb", "lib.rs", "two", "(a-192) as u32*64", "(a-192) as u32*32"),
    ("mb", "lib.rs", "three", "v<0xd800||v>0xdfff", "v<0xd800||v>0xdffe"),
    ("mb", "lib.rs", "three", "v>=0x800&&", ""),
    ("mb", "lib.rs", "run_inner", "bytes-used>=16&&room-made>=16&&", "bytes-used>=16&&"),
    ("mb", "lib.rs", "run_inner", "bytes-used>=16&&room-made>=16&&", "room-made>=16&&"),
    ("mb", "lib.rs", "run_inner", "%4096<=4080", "%4096<=4081"),
    ("mb", "lib.rs", "run_inner", "        if c==0 {\n            break;\n        }\n", ""),
    ("mb", "lib.rs", "run_inner", "if plain>2 {", "if plain>1 {"),
    ("mb", "lib.rs", "run_inner", "if c>244||bytes-used<4", "if c>244||bytes-used<3"),
    ("mb", "lib.rs", "run_inner", "                    used+=16;\n                    made+=16;", "                    used+=17;\n                    made+=16;"),
    ("velc-base", "arch/valist.rs", "register_step", "if next <= 0 {", "if next < 0 {"),
    ("velc-base", "arch/valist.rs", "register_step", "return (None, offset);", "return (None, 0);"),
    ("velc-base", "arch/valist.rs", "register_step", "{ None }, next)", "{ None }, offset)"),
    ("velc-base", "arch/valist.rs", "register_step", "{ Some(offset) }", "{ Some(next) }"),
    ("velc-base", "arch/valist.rs", "quad_padding", "{ 0 }", "{ 16 }"),
    ("velc-base", "arch/valist.rs", None, "", """fn padding_of_sixteen(low: u8)
    requires low <= 16,
{
    let _ = quad_padding(low);
}"""),
    ("velc-base", "arch/valist.rs", "register_step", "if offset >= 0 {", "if offset > 0 {"),
    ("velc-base", "arch/valist.rs", "quad_padding", "16 - low", "15 - low"),
    ("mb", "wide16_aarch64.rs", "ascii", "odd_marks(src,i)", "zero_marks(src,i)"),
    ("mb", "wide16_aarch64.rs", "text", "zero_marks(src,i)", "odd_marks(src,i)"),
    # Two windows of 8 for 7 bytes, a gap between two windows, and one behind the end.
    ("mb", "wide16_aarch64.rs", "widen_part", "if n>=8 {", "if n>=7 {"),
    ("mb", "wide16_aarch64.rs", "widen_part", "if n>=8 {", "if n>9 {"),
    ("mb", "wide16_aarch64.rs", "widen_part", "n-4", "n-3"),
    ("execpath", "variadic.rs", "lane/2", "(false,n-6)", "(false,n-5)"),
    ("posix", "posix.rs", "normalize_stat/1", "reserved:[0;2],..s", "reserved:[0;2],ino:0,..s"),
    ("stdio", "float80_decimal.rs", "has_seed_tail/2", "{ sig&0x7_ffff_", "{ sig&0x3_ffff_"),
    ("ldso", "machine_aarch64.rs", "const", "pub const DTPMOD: u32 = 1028;", "pub const DTPMOD: u32 = 1029;"),
    ("ldso", "machine_aarch64.rs", "const", "pub const TLSDESC: u32 = 1031;", "pub const TLSDESC: u32 = 1030;"),
]
ARM_SCALING = [
    ("velc-bytes", "scale.rs", "scalbn/2", "let p = plan(n, 1023, 53);", "let p = plan(0, 1023, 53);"),
    ("velc-bytes", "scale.rs", "scalbnf/2", "let p = plan32(n);", "let p = plan32(0);"),
    ("velc-c", "math.rs", "scalbn/2", "scale::scalbn(x, n)", "scale::scalbn(x, 0)"),
    ("velc-c", "math.rs", "scalbnf/2", "scale::scalbnf(x, n)", "scale::scalbnf(x, 0)"),
    ("velc-bytes", "scale.rs", "ldexp/2", "scalbn(x, n)", "scalbn(x, 0)"),
    ("velc-bytes", "scale.rs", "ldexpf/2", "scalbnf(x, n)", "scalbnf(x, 0)"),
    ("velc-bytes", "scale.rs", "scalbln/2", "scalbn(x, narrow(n))", "scalbn(x, n as i32)"),
    ("velc-bytes", "scale.rs", "scalblnf/2", "scalbnf(x, narrow(n))", "scalbnf(x, n as i32)"),
    ("velc-c", "math.rs", "ldexp/2", "scale::ldexp(x, n)", "scale::ldexp(x, 0)"),
    ("velc-c", "math.rs", "ldexpf/2", "scale::ldexpf(x, n)", "scale::ldexpf(x, 0)"),
    ("velc-c", "math.rs", "scalbln/2", "scale::scalbln(x, n)", "scale::scalbln(x, 0)"),
    ("velc-c", "math.rs", "scalblnf/2", "scale::scalblnf(x, n)", "scale::scalblnf(x, 0)"),
]
X86_ENV = [
    ("velc-bytes", "fenv.rs", "checked_fesetenv_x86", "if env.addr() == usize::MAX", "if true"),
    ("velc-c", "fenv_x86_entry.rs", "fesetenv", "\n    r\n", "\n    r ^ 1\n"),
]
X86_THREAD_SELF = ("thread_unit", "standalone.rs", "__velc_self/2", "\n    current_record()\n", "\n    core::ptr::null_mut()\n")
SCALAR_NAN = [
    ("velc-c", "math.rs", "nan", "decode_binary64(scale::nan(tag))", "decode_binary64(scale::nan(tag) ^ 1)"),
    ("velc-c", "math.rs", "nanf", "decode_binary32(scale::nanf(tag))", "decode_binary32(scale::nanf(tag) ^ 1)"),
]
ROWS += SCALAR_NAN
POST_ONLY += [*SCALAR_NAN, X86_RECORD_HEAD, ARM_RECORD_HEAD, *X86_DECOMP, *ARM_INTEGER, *ARM_SELECTION,
              *X86_INTEGER, *ARM_SCALING, *X86_ENV, X86_THREAD_SELF, *X86_SELECTION]
if platform.machine() in ("aarch64", "arm64"):
    ROWS += AARCH64_ROWS + ARM_INTEGER + ARM_SELECTION + ARM_SCALING
else:
    ROWS += X86_64_ROWS + X86_DECOMP + X86_INTEGER + X86_ENV + [X86_THREAD_SELF] + X86_SELECTION + [
        ("strtod", "scaled.rs", "certify", "if rem >= d {", "if rem > d {"),
        ("strtod", "scaled.rs", "certify", "else if rem < d - rem", "else if rem <= d - rem"),
        ("strtod", "scaled.rs", "certify", "exponent: e - 63", "exponent: e - 62"),
    ]
# Z3's stream can put its "WARNING: " in front of a line of Verus.
REJECTED = re.compile(r"^(?:WARNING: )?error: (postcondition|precondition|invariant|assertion|loop invariant|possible|"
                      r"callee may open invariants|unable to prove|could not prove termination|decreases|requires|`bit_vector` assertion|(?:constructed )?value may fail to meet|cannot show (?:invariant|atomic precondition) holds)[^\n]*\n\s*--> ([^\n:]+):(\d+):", re.M)

# Used twice, for too long or from outside, given to other threads, or without the promise that it asks for.
MOVED = re.compile(r"^error(?:: lifetime may not live long enough|\[E(?:0382|0133|0507|0515|0597|0603)\]|\[E0277\]: `[^`\n]*` cannot be (?:(?:sent|shared) between threads|unpinned))[^\n]*\n\s*--> ([^\n:]+):(\d+):", re.M)


# With MUTANTS_WHOLE=1 every wrong version is tried on its whole unit.
WHOLE = os.environ.get("MUTANTS_WHOLE") == "1"
WHOLES = []
# A wrong version can need a longer search than the right one until the failed
# claim is found. A search that ends without an answer is still no refusal. The
# right version keeps the limit of the ordinary proof.
WRONG_LIMIT = 50
LONGER = ("--rlimit", str(WRONG_LIMIT))
Z3_COUNTS_PER_UNIT = 3_000_000  # RLIMIT_PER_SECOND_Z3 in the pinned Verus.
LOCK, RIGHT = threading.Lock(), {}


def body(text, name):
    """Offsets of a function, from its header to the next one at the same depth.

    NAME/1 and NAME/2 choose between two functions with that name, one per target.
    "const" is a constant of the file; what is rejected are the functions that use it.
    """
    if name in (None, "const"):
        return 0, len(text)
    name, _, place = name.partition("/")
    heads = list(re.finditer(rf"^[^\n/]*\bfn {re.escape(name)}\b", text, re.M))
    if len(heads) != (2 if place else 1):
        raise ValueError(f"{len(heads)} functions named {name}")
    start = heads[int(place or 1) - 1].start()
    depth, opened = 0, False
    for m in re.finditer(r"[{}]", text[start:]):
        depth += 1 if m.group() == "{" else -1
        # A contract may contain blocks of its own, so the function only ends
        # at a closing brace in the first column or on the last line of it.
        opened = opened or depth > 0
        end = start + m.end()
        rest = text[end:]
        if opened and depth == 0 and re.match(r"[ \t]*\n(\s*\n)*\s*(#\[|//|pub|fn|spec|proof|const|\}|$)", rest):
            return start, end
    raise ValueError(f"no end of {name}")


MODULE_ITEM = re.compile(r'((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))?\s+)?\bmod\s+(\w+)\s*([;{])|[({\[]')
CFG = re.compile(r'#\!?\[\s*cfg\s*\((.*?)\)\s*\]', re.S)
INNER_ATTRS = re.compile(r'(?:\s*#!\[[^\]]*\])*')


def module(root, path, machine, command=()):
    """Return definite local membership and, separately, a unique verifier module name."""
    root, path = root.resolve(), path.resolve()
    places = {}
    flags = {right for left, right in zip(command, command[1:]) if left == "--cfg"}
    enabled = {f'target_arch="{machine}"', "verus_keep_ghost", "verus_keep_ghost_body", *flags} | {
        n for n in ledger.KNOWN if ledger.KNOWN[n]}
    unsupported_mount = re.compile(r'cfg_attr\s*\([^\]]*\b(?:cfg\s*\(|path\s*=)')

    def active(attrs):
        unknown = False
        for pred in CFG.findall(attrs):
            try:
                tree = ledger.parse(pred)
            except ledger.Stop:
                unknown = True
                continue
            atoms = ledger.atoms(tree)
            if all(n in enabled or n in ledger.KNOWN or n in {"test", "kani"}
                   or n.startswith("target_arch=") for n in atoms):
                if not ledger.holds(tree, enabled):
                    return False
            else:
                unknown = True
        # A cfg_attr can itself add a cfg; keep such mounts possible, not definite.
        return None if unknown or unsupported_mount.search(attrs) else True

    def visit(file, name, home, certainty, seen):
        if file in seen or not file.is_file():
            return
        text = file.read_text()
        code = mask(text)
        inner = INNER_ATTRS.match(code)
        status = active(text[:inner.end()])
        if status is False:
            return
        certainty = certainty and status is True
        if file == path:
            places[name] = places.get(name, False) or certainty
            return

        def walk(start, end, scope, home, definite, inline=False):
            while m := MODULE_ITEM.search(code, start, end):
                start = m.end()
                if m[1] is None:
                    start = block_end(code, m.start()) or end
                    continue
                attrs = text[m.start(1):m.end(1)]
                status = active(attrs)
                child = (*scope, m[2])
                if m[3] == "{":
                    close = block_end(code, start - 1) or end
                    inner_end = INNER_ATTRS.match(code, start, close - 1).end()
                    inside = active(text[start:inner_end])
                    if status is not False and inside is not False:
                        walk(inner_end, close - 1, child, home / m[2], definite and status is True and inside is True, True)
                    start = close
                elif status is not False:
                    if mount := re.search(r'#\[\s*path\s*=\s*"([^"]+)"\s*\]', attrs):
                        there = ((home if inline else file.parent) / mount[1]).resolve()
                        child_home = there.parent
                    else:
                        there, child_home = home / f"{m[2]}.rs", home / m[2]
                        if not there.exists():
                            there = child_home / "mod.rs"
                    visit(there.resolve(), child, child_home, definite and status is True, seen | {file})

        walk(inner.end(), len(code), name, home, certainty)

    visit(root, (), root.parent, True, set())
    return any(places.values()), "::".join(next(iter(places))) if len(places) == 1 and any(places.values()) else None


def diagnostic_path(path, cwd):
    return (pathlib.Path(cwd) / path).resolve()


def failed_post(run, path, first, last, cwd, expected="postcondition"):
    return {kind for kind, p, line in REJECTED.findall(run.stderr)
            if diagnostic_path(p, cwd) == path and first <= int(line) <= last} == {expected}


def failed_file_admission(run, path, cwd):
    lines = path.read_text().splitlines()
    return any(kind == "assertion" and diagnostic_path(p, cwd) == path and 0 < int(n) <= len(lines) and
               lines[int(n) - 1].strip() == "assert(c.lock.calls.trace.now().admitted.contains(key));"
               for kind, p, n in REJECTED.findall(run.stderr))


def moves(run, row, cwd):
    return [(diagnostic_path(m[1], cwd), int(m[2])) for m in MOVED.finditer(run.stderr)
            if row != INITIAL_BORROW or "error[E0507]" in m[0]]


def failure(run):
    """No signal, successful exit, or successful summary establishes a refusal."""
    if run.returncode <= 0:
        return False, None
    try:
        result = json.loads(run.stdout).get("verification-results")
    except (ValueError, AttributeError):
        return not re.search(r'"success"\s*:\s*true', run.stdout), None
    return not (result and result.get("success")), result


def refused(run, path, row, first, last, cwd):
    """The verifier refuses the function: a failed proof, or a right used twice."""
    failed, result = failure(run)
    if not failed:
        return False
    if row == FILE_CALL and not failed_file_admission(run, path, cwd):
        return False
    if row == FRAME_BYPASS and not failed_post(run, path, first, last, cwd, "callee may open invariants"):
        return False
    if row in POST_ONLY and not failed_post(run, path, first, last, cwd):
        return False
    if row in ASSERT_ONLY and not failed_post(run, path, first, last, cwd, "assertion"):
        return False
    if any(p == path and first <= n <= last for p, n in moves(run, row, cwd)):
        return True
    if row == INITIAL_BORROW:
        return False
    places = [(diagnostic_path(p, cwd), int(n)) for _, p, n in REJECTED.findall(run.stderr)]
    return bool(result and result.get("errors") and any(p == path and first <= n <= last for p, n in places))


def proved(key, run):
    """The unchanged function passes isolated verification at the default resource
    limit, checked once. Without this a
    function that never passes alone would seem to refuse every wrong version."""
    with LOCK:
        lock = RIGHT.setdefault(key, [threading.Lock(), None])
    with lock[0]:
        if lock[1] is None:
            answer = run()
            try:
                result = json.loads(answer.stdout)["verification-results"]
                # Verus reports "success" only for a whole crate.
                lock[1] = (answer.returncode == 0 and result["encountered-error"] is False and result["encountered-vir-error"] is False
                           and result["errors"] == 0 and result["verified"] > 0)
            except (ValueError, KeyError):
                lock[1] = False
    return lock[1]


@contextlib.contextmanager
def source_tree(cache, scratch, relative):
    """Reuse only a private source copy. Outputs and changed imports stay in the fresh scratch directory."""
    saved = cache / f"sources-{threading.get_ident()}"
    tree = pathlib.Path(scratch) / "crates"
    if saved.exists():
        saved.rename(tree)
    else:
        shutil.copytree(ROOT / "crates", tree)
    try:
        yield tree
    finally:
        shutil.copyfile(ROOT / "crates" / relative, tree / relative)
        tree.rename(saved)


def enclosing_macro(text, edit):
    code = mask(text)
    for m in re.finditer(r"^\s*macro_rules!\s+(\w+)\s*\{", code, re.M):
        if m.end() <= edit < (block_end(code, m.end() - 1) or m.end()):
            return m[1]
    return None


def macro_sites(home, macro, entry):
    for path in home.rglob("*.rs"):
        code = mask(path.read_text())
        invocation = "defined" if entry else macro
        for m in re.finditer(rf"^[ \t]*{re.escape(invocation)}!\s*([{{(\[])", code, re.M):
            end = block_end(code, m.end() - 1)
            if end is not None and (not entry or code[m.end():end - 1].split() == [macro]):
                yield path.resolve(), code.count("\n", 0, m.start()) + 1


def source_file(unit, file, folder):
    return file if unit == "core" or file.startswith("velc-") else f"{folder}/src/{file}"


def check_anchors():
    import bounded
    bounded.check_anchors()
    for unit, file, name, right, _ in dict.fromkeys(ROWS + AARCH64_ROWS + X86_64_ROWS + X86_DECOMP + ARM_INTEGER + ARM_SELECTION + X86_INTEGER + [X86_THREAD_SELF] + X86_SELECTION):
        if name is None and not right:
            continue  # appended control
        relative = source_file(unit, file, unit if unit.startswith("velc-") else f"velc-{unit}")
        try:
            text = (ROOT / "crates" / relative).read_text()
            unique_anchor(text, right, *body(text, name))
        except (OSError, ValueError) as error:
            raise SystemExit(f"{unit}/{file} {name}: stale row: {error}") from None
    print("Verus and Kani source anchors match, without running either verifier")


def check(row, command, below, run_wrong=subprocess.run):
    unit, file, name, right, wrong = row
    label = f"{unit}/{file} {name or 'file'}: {right!r} -> {wrong!r}".replace("\n", " ")
    # A crate gets only what is below it.
    whole = unit in below.uses
    plain, macro = command, None
    command = [*plain, *below.imports("verus", unit if whole else None)]
    core = unit == "core"
    folder = unit if whole else f"velc-{unit}"
    relative = source_file(unit, file, folder)
    with tempfile.TemporaryDirectory(prefix="mutant-") as scratch, source_tree(below.out, scratch, relative) as tree:
        shutil.copy(ROOT / "rust-toolchain.toml", scratch)
        path = (tree / relative).resolve()
        root = tree / ("velc-ffi/src/lib.rs" if core else f"{folder}/src/{'lib' if whole else 'standalone'}.rs")
        text, at = path.read_text(), None
        if name is None and not right:
            path.write_text(text + "verus! {\n" + wrong + "\n}\n")
            # The added lines, in which the refusal has to be.
            name, first, last = "", text.count("\n") + 1, sys.maxsize
        else:
            try:
                start, end = body(text, name)
                at = unique_anchor(text, right, start, end)
            except ValueError as error:
                return label, f"stale row: {error}"
            path.write_text(text[:at] + wrong + text[at + len(right):])
            first = text.count("\n", 0, start) + 1
            last = text.count("\n", 0, end) + 1 + wrong.count("\n") - right.count("\n")
        local, inside = module(root.resolve(), path, below.machine, command)
        if not local and (crate := file.partition("/")[0]) in (below.below(unit) if whole else below.uses):
            # Prove the changed dependency and the other imports with it. The
            # caller of the macro must fail, not one of its dependencies.
            wrongly = crates.Crates(below.uses, pathlib.Path(scratch), pathlib.Path(scratch) / "made", below.verus, below.machine, below.shared)
            for one in wrongly.below(unit) if whole else wrongly.uses:
                if problem := wrongly.verify(one)[1]:
                    return label, f"{one} itself does not pass, so the row belongs there: {problem[:300]}"
            command = [*plain, *wrongly.imports("verus", unit if whole else None)]
            if at is not None:
                macro = enclosing_macro(text, at)
        expected = ENTRY_OBLIGATIONS.get(row)
        if file == ENTRY and (expected is None or macro != expected[0]):
            return label, "the edited entry has no changed import and matching comparison macro"
        target = pathlib.Path(scratch) / "mutant.o"
        crate = {"rt": "velc_runtime", "core": "velc"}.get(unit, folder.replace("-", "_"))
        # First the changed function alone, which is the same question to the solver as in
        # the whole unit and takes a fraction of the time. Only a refusal in the right place
        # counts; after anything else the whole unit decides.
        if name and name != "const" and not WHOLE and inside is not None:
            def alone(source, where, *more):
                return (run_wrong if more else subprocess.run)(
                    [*command, *more, "--output-json", "--crate-name", crate, "--crate-type", "lib", "--edition", "2021" if core else "2024",
                     "-Cpanic=abort", *(["--verify-only-module", inside] if inside else ["--verify-root"]),
                     "--verify-function", "*" + name.partition("/")[0], str(source)], text=True, capture_output=True, cwd=where)
            if (refused(alone(root, scratch, *LONGER), path, row, first, last, scratch)
                    and proved((unit, file, name), lambda: alone(ROOT / "crates" / root.relative_to(tree), scratch))):
                return label, None
        WHOLES.append(label)
        run = run_wrong(
            [*command, *LONGER, "--output-json", "--compile", "--crate-name", crate, "--crate-type", "lib",
             "--edition", "2021" if core else "2024", "-Cpanic=abort", "-Copt-level=3", "-Crelocation-model=pic",
             "-Ccodegen-units=1", "--emit=obj", "-o", str(target), str(root)],
            text=True, capture_output=True, cwd=scratch)
        failed, result = failure(run)
        if not failed or target.exists():
            return label, "not a completed refusal: " + run.stderr[:300]
        if row == FILE_CALL and not failed_file_admission(run, path, scratch):
            return label, "expected the FILE ticket admission assertion to fail: " + run.stderr[:300]
        if row == FRAME_BYPASS and not failed_post(run, path, first, last, scratch, "callee may open invariants"):
            return label, "expected the unframed call to violate the invariant mask: " + run.stderr[:300]
        if row in (LCAT_WRITE_LOAN, GMTIME_ADDRESS) and not failed_post(run, path, first, last, scratch, "precondition"):
            return label, "expected only the missing loan precondition to fail: " + run.stderr[:300]
        if row in POST_ONLY and not failed_post(run, path, first, last, scratch):
            return label, "expected only a postcondition failure: " + run.stderr[:300]
        if row in ASSERT_ONLY and not failed_post(run, path, first, last, scratch, "assertion"):
            return label, "expected only an assertion failure: " + run.stderr[:300]
        if file != ENTRY and any(p == path and first <= n <= last for p, n in moves(run, row, scratch)):
            return label, None
        if row == INITIAL_BORROW:
            return label, "expected a move out of a borrow at At::initial: " + run.stderr[:500]
        if not result or not result.get("errors"):
            return label, "accepted or not compiled: " + run.stderr[:300]
        places = [(diagnostic_path(p, scratch), int(n)) for kind, p, n in REJECTED.findall(run.stderr)
                  if expected is None or kind == expected[1]]
        if macro:
            # The verifier names the line where the unit calls the macro.
            if not set(macro_sites(root.parent, macro, file == ENTRY)).intersection(places):
                return label, f"rejected elsewhere: {places or run.stderr[:300]}"
        elif not (places and name == "const") and not any(p == path and (name is None or first <= n <= last) for p, n in places):
            return label, f"rejected elsewhere: {places or run.stderr[:300]}"
    return label, None


def refusal_margin(runs):
    """Largest failed function's total, not a sum across functions or attempts."""
    if any("resource limit (rlimit) exceeded" in run.stderr for run in runs):
        return f"exhausted at {WRONG_LIMIT}", True
    counts = []
    for run in runs:
        if not failure(run)[0] or not REJECTED.search(run.stderr):
            continue
        try:
            modules = json.loads(run.stdout)["times-ms"]["smt"]["smt-run-module-times"]
            failed = [f["rlimit"] for m in modules for f in m["function-breakdown"] if not f["success"]]
        except (ValueError, KeyError, TypeError):
            failed = []
        if not failed or any(type(n) is not int or n < 0 for n in failed):
            return "missing Z3 resource counts", True
        counts.extend(failed)
    if not counts:
        if any(failure(run)[0] and MOVED.search(run.stderr) for run in runs):
            return "not SMT (ownership)", False
        return "missing refusal diagnostics", True
    peak = max(counts)
    units = f"{peak / Z3_COUNTS_PER_UNIT:.7f}/{WRONG_LIMIT}"
    return units, 2 * peak > WRONG_LIMIT * Z3_COUNTS_PER_UNIT


def asked(units, rows):
    """Select whole units or unit:function, refusing requests without a row."""
    def labels(row):
        unit, _, name, *_ = row
        if row in ENTRY_OBLIGATIONS:
            return {unit, f"{unit}:entry:{ENTRY_OBLIGATIONS[row][0]}"}
        return {unit, f"{unit}:{name.partition('/')[0]}"} if name else {unit}

    if duplicate := next((r for r, count in collections.Counter(rows).items() if count > 1), None):
        raise SystemExit(f"duplicate wrong version: {duplicate!r}")
    requested = set(units)
    seen, selected = set(), []
    for row in rows:
        matches = requested & labels(row)
        if not requested or matches:
            selected.append(row)
            seen.update(matches)
    if unknown := sorted(requested - seen):
        raise SystemExit(f"no wrong versions of {' '.join(unknown)}; there are some of {' '.join(sorted({r[0] for r in rows}))}")
    return selected


def group(row):
    # File and constant mutations always need the whole unit and have no shared positive control.
    return row if row[2] in (None, "const") else row[:3]


def shard(rows, first, parts):
    # Spread expensive units across machines as well as balancing the total number of checks.
    loads, owner = [0] * parts, {}
    units = collections.defaultdict(lambda: [0] * parts)
    for key, count in collections.Counter(map(group, rows)).most_common():
        local = units[key[0], len(key) == 3]
        part = min(range(parts), key=lambda i: (local[i], loads[i]))
        owner[key] = part
        cost = count + (len(key) == 3)
        local[part] += cost
        loads[part] += cost
    return [r for r in rows if owner[group(r)] == first]


def test_mounts():
    from types import SimpleNamespace
    from unittest.mock import patch

    with tempfile.TemporaryDirectory() as scratch:
        tree = pathlib.Path(scratch) / "crates"
        caller = tree / "velc-fixture/src/standalone.rs"
        imported = tree / "velc-base/src/lib.rs"
        caller.parent.mkdir(parents=True)
        imported.parent.mkdir(parents=True)
        relative = "velc-base/src/lib.rs"
        original = "macro_rules! witness { () => { true }; }\n"
        imported.write_text(original)
        mount = f'#[path = "{imported}"] mod active;'
        dormant = f'#[cfg(test)]\n#[path = "{imported}"] mod dormant;\n'
        caller.write_text(f'mod nested {{\n    {mount}\n}}\n{dormant}')
        assert module(caller, imported, "aarch64") == (True, "nested::active")
        caller.write_text(caller.read_text() + f'mod other {{\n    {mount}\n}}\n')
        assert module(caller, imported, "aarch64") == (True, None)

        @contextlib.contextmanager
        def copied(_cache, work, _relative):
            yield pathlib.Path(shutil.copytree(tree, pathlib.Path(work) / "crates"))

        dormant = dormant.replace(str(imported), "../../velc-base/src/lib.rs")
        (tree / ENTRY).write_text(original)
        inline = 'mod dormant {\n    #![cfg(test)]\n    #[path = "../../../velc-base/src/lib.rs"] mod local;\n}\n'
        for relative, name, uses, line, kind, accepted in (
                (relative, "const", "witness!();\n", 1, "postcondition", True),
                (relative, "const", dormant + "witness!();\n", 3, "postcondition", True),
                (relative, "const", inline + "witness!();\n", 5, "postcondition", True),
                (ENTRY, None, "defined! { other }\ndefined! { witness }\n", 2, "postcondition", True),
                (ENTRY, None, "defined! { other }\ndefined! { witness }\n", 1, "postcondition", False),
                (ENTRY, None, "defined! { witness other }\n", 1, "postcondition", False),
                (ENTRY, None, "defined! { witness }\n", 1, "precondition", False),
                (ENTRY, None, "defined! { witness }\n", 1, "assertion", False)):
            caller.write_text(uses)
            assert module(caller, (tree / relative), "aarch64") == (False, None)
            order = []
            lower = SimpleNamespace(uses={"velc-base": ()}, out=tree.parent, verus="verus", machine="aarch64", shared=None,
                                    imports=lambda *_: ["original-imports"])

            def changed(_uses, work, *_args):
                assert (work / "crates" / relative).read_text() == original.replace("true", "false")
                def verify(crate):
                    order.append(crate)
                    return None, None
                return SimpleNamespace(uses=lower.uses, verify=verify, imports=lambda *_: ["changed-imports"])

            def diagnostic(args, **options):
                assert order == ["velc-base"] and "changed-imports" in args and "original-imports" not in args
                file = pathlib.Path(args[-1])
                result = json.dumps({"verification-results": {"success": False, "errors": 1}})
                return subprocess.CompletedProcess(args, 1, result, f"error: {kind} not satisfied\n --> {file}:{line}:")

            row = "fixture", relative, name, "true", "false"
            with patch.dict(globals(), source_tree=copied), patch.object(crates, "Crates", changed), \
                    patch.dict(ENTRY_OBLIGATIONS, {row: ("witness", "postcondition")} if relative == ENTRY else {}):
                _, failure = check(row, [], lower, diagnostic)
                assert (failure is None if accepted else failure.startswith("rejected elsewhere")), failure
    math = ROOT / "crates/velc-math/src"
    core = ROOT / "crates/velc-ffi/src/lib.rs"
    for arch in ledger.ARCHES:
        assert module(core, math / "core.rs", arch) == (True, "math")
        assert module(math / "lib.rs", math / "core.rs", arch) == (False, None)
    print("dormant and ambiguous mount controls passed; imported entry edit requires its own defined! site")


def test():
    """Names that have no row are refused, alone and beside others."""
    check_anchors()
    test_mounts()
    rows, bad = [("one", "a.rs", "f/1"), ("two", "b.rs", "f"), ("one", "a.rs", "g")], 0
    cases = (((), rows), (("one",), [rows[0], rows[2]]), (("two", "one"), rows),
             (("three",), None), (("one", "three"), None), (("three", "two"), None), (("",), None),
             (("one:f",), rows[:1]), (("one", "one:missing"), None), (("two", "one:f"), rows[:2]))
    for units, want in cases:
        try:
            got = asked(units, rows)
        except SystemExit:
            got = None
        if got != want:
            bad += 1
            print(f"wrong: {units}: {got}")
    asked((), ROWS)
    for row, (symbol, _) in ENTRY_OBLIGATIONS.items():
        if asked((f"{row[0]}:entry:{symbol}",), ROWS) != [row]:
            raise SystemExit(f"entry selection did not isolate {symbol}")
    try:
        asked(("two",), [*rows, rows[0]])
    except SystemExit as error:
        if not str(error).startswith("duplicate wrong version:"):
            raise
    else:
        raise SystemExit("duplicate wrong version was accepted")

    def functions(rows):
        return {r[:3] for r in rows if r[2] not in (None, "const")}

    for n in (1, 2, 3, 4, 6):
        groups = [shard(ROWS, i, n) for i in range(n)]
        if (collections.Counter(r for rows in groups for r in rows) != collections.Counter(ROWS)
                or sum(len(functions(rows)) for rows in groups) != len(functions(ROWS))):
            raise SystemExit(f"lost, duplicated or split a function in {n} parts")
    # A failure in a different module with the same basename and line is not a refusal.
    cwd = ROOT
    path = ROOT / "crates/one/src/lib.rs"
    result = json.dumps({"verification-results": {"success": False, "errors": 1}})
    for place, wanted in ((str(path), True), ("crates/one/src/lib.rs", True), ("crates/two/src/lib.rs", False)):
        for message in ("error: postcondition not satisfied", "error[E0382]: use of moved value"):
            run = subprocess.CompletedProcess([], 1, result, f"{message}\n --> {place}:12:")
            if refused(run, path, None, 12, 12, cwd) != wanted:
                raise SystemExit(f"wrong refusal for {place}: {message}")
    print("same-basename diagnostic swap rejected")
    # Only proof diagnostics can have the Z3 prefix, and the run must really fail.
    proof, post = "error: assertion failed", "error: postcondition not satisfied"
    ownership = "error[E0382]: use of moved value"
    success = json.dumps({"verification-results": {"success": True, "errors": 0}})
    for error in (proof, post, ownership):
        for prefix in ("", "WARNING: "):
            log = f"{prefix}{error}\n --> {path}:12:"
            for code, data, want in ((1, result, not prefix or error != ownership), (-9, "", False),
                                     (-9, result, False), (1, success, False), (0, result, False)):
                run = subprocess.CompletedProcess([], code, data, log)
                for row, eligible in ((None, True), *((r, error == proof) for r in ASSERT_ONLY),
                                      (ARM_SCALING[0], error == post), (X86_ENV[0], error == post)):
                    if refused(run, path, row, 12, 12, cwd) != (want and eligible):
                        raise SystemExit(f"wrong refusal for {row}: {prefix}{error} at exit {code} with {data!r}")
    exhausted = f"WARNING: error: function body check: resource limit (rlimit) exceeded\n --> {path}:12:"
    if refused(subprocess.CompletedProcess([], 1, result, exhausted), path, None, 12, 12, cwd):
        raise SystemExit("accepted a resource limit as a refusal")
    from mutation import VERUS_ERROR
    if VERUS_ERROR.findall("WARNING: error: assertion failed\n") != ["assertion failed"]:
        raise SystemExit("the mutation survey lost a solver-prefixed diagnostic")
    # A later wrong version must see neither a previous edit nor its compiler output.
    relative = "velc-base/src/lib.rs"
    original = (ROOT / "crates" / relative).read_bytes()
    with tempfile.TemporaryDirectory() as cache:
        for _ in range(2):
            with tempfile.TemporaryDirectory() as scratch, source_tree(pathlib.Path(cache), scratch, relative) as tree:
                if (tree / relative).read_bytes() != original or (tree.parent / "mutant.o").exists():
                    raise SystemExit("a previous mutant survived")
                (tree / relative).write_bytes(b"wrong")
                (tree.parent / "mutant.o").touch()
    print(f"{len(cases)} lists of names, {bad} wrong")
    return bool(bad)


def test_margin():
    def attempt(*funcs, diagnostic="error: precondition not satisfied\n --> test.rs:12:"):
        stats = {"function-breakdown": [{"rlimit": cost, "success": success} for cost, success in funcs]}
        result = {"times-ms": {"smt": {"smt-run-module-times": [stats]}}}
        return subprocess.CompletedProcess([], 1, json.dumps(result), diagnostic)

    half = WRONG_LIMIT * Z3_COUNTS_PER_UNIT // 2
    small = attempt((0, False))
    cases = [
        ([attempt((half, False), (half + 1, True)), small], ("25.0000000/50", False)),
        ([small, attempt((half + 1, False))], ("25.0000003/50", True)),
        ([attempt(diagnostic="error: function body check: resource limit (rlimit) exceeded"), small], ("exhausted at 50", True)),
        ([attempt((None, False)), small], ("missing Z3 resource counts", True)),
        ([attempt(diagnostic="error[E0382]: use of moved value\n --> test.rs:12:")], ("not SMT (ownership)", False)),
        ([attempt(diagnostic="error: unrelated failure")], ("missing refusal diagnostics", True)),
    ]
    for runs, expected in cases:
        if (got := refusal_margin(runs)) != expected:
            raise SystemExit(f"margin: {got}, expected {expected}")
    print(f"{len(cases)} refusal margin checks")
    return False


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--verus", help="directory of the verifier; default is verus on PATH")
    cli.add_argument("--jobs", type=int, default=min(8, len(os.sched_getaffinity(0))) if hasattr(os, 'sched_getaffinity') else 4)
    cli.add_argument("units", nargs="*", help="only these units or unit:function; MUTANTS=K/N selects a balanced part")
    cli.add_argument("--margin", action="store_true", help="measure each refusal; fail above half the Verus resource limit or without a reliable count")
    cli.add_argument("--test", action="store_true", help="run the runner's self-checks without Verus")
    args = cli.parse_args()
    if args.test:
        return test() or test_margin()
    rows = asked(args.units, ROWS)
    verus = pathlib.Path(args.verus) if args.verus else pathlib.Path(shutil.which("verus")).resolve().parent
    command = [str(verus / "verus")]
    if part := os.environ.get("MUTANTS"):
        first, parts = map(int, part.split("/"))
        if not 0 <= first < parts:
            raise ValueError(f"no part {part}")
        print(f"part {first} of 0 to {parts - 1}, {len(rows)} wrong versions in all")
        rows = shard(rows, first, parts)
    # One row of each function, then the second ones, so that few wait for the same right version.
    turn = collections.Counter()
    turns = [turn.update([group(r)]) or turn[group(r)] for r in rows]
    rows = [r for _, r in sorted(zip(turns, rows), key=lambda pair: pair[0])]
    def measured(row):
        if not args.margin:
            return (*check(row, command, below), None)
        runs = []

        def timed(cmd, **kwargs):
            result = subprocess.run([cmd[0], "--time-expanded", *cmd[1:]], **kwargs)
            runs.append(result)
            return result

        label, problem = check(row, command, below, timed)
        return label, problem, refusal_margin(runs) if runs else None

    failed = margin_failed = 0
    with tempfile.TemporaryDirectory(prefix="crates-") as made, futures.ThreadPoolExecutor(args.jobs) as pool:
        below = crates.made(ROOT, made, verus, plain=False)
        for label, problem, margin in pool.map(measured, rows):
            if problem:
                failed += 1
                print(f"FAIL {label}\n     {problem}")
            if margin is not None:
                units, over = margin
                margin_failed += over
                print(f"{'FAIL margin' if over else 'MARGIN'} {units} {label}")
    print(f"{len(WHOLES)} of them took the whole unit; {sum(v[1] is True for v in RIGHT.values())} of {len(RIGHT)} functions pass alone as they are")
    print(f"{len(rows) - failed} of {len(rows)} wrong versions rejected in the changed function")
    if args.margin:
        print(f"{margin_failed} over half the resource limit or without a reliable margin")
    return bool(failed or margin_failed) or not rows


if __name__ == "__main__":
    sys.exit(main())
