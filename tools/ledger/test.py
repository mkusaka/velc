#!/usr/bin/env python3
"""Tests of the ledger on small sources. usage: test.py"""
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.dont_write_bytecode = True
import ledger  # noqa: E402

BOTH = {"aarch64", "x86_64"}
HEAD = "\t".join(ledger.NOTE_COLUMNS) + "\n"


def rows_of(files, units=None, notes=""):
    """The rows of a tree given as {path below crates/: text}."""
    with tempfile.TemporaryDirectory() as root:
        root = pathlib.Path(root)
        for name, text in files.items():
            path = root / "crates" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        facts = ledger.scan(root, sorted(f"crates/{n}" for n in files))
        units = units or [("one", "crates/velc-one/src/standalone.rs", BOTH)]
        return ledger.ledger(facts, units, root, notes)


def one(text, notes=""):
    return rows_of({"velc-one/src/standalone.rs": text}, notes=notes)


def brief(rows, *columns):
    return [tuple(r[c] for c in columns) for r in rows]


class Syntax(unittest.TestCase):
    def test_words_in_text_are_not_code(self):
        rows = one('''
// unsafe { } in a comment, /* unsafe fn */
/* unsafe { asm!("") } /* unsafe */ */
/// unsafe fn in documentation, #[verifier::external_body]
fn f() -> &'static str { let _ = r#"unsafe { admit() }"#; let _c = 'u'; "unsafe { x }" }
const C: &core::ffi::CStr = c"unsafe";
macro_rules! say { () => { "unsafe" } }
''')
        self.assertEqual(rows, [])

    def test_nested_blocks(self):
        rows = one('''
unsafe fn g() {}
fn f(p: *const u8) -> u8 {
    // SAFETY: outer.
    unsafe {
        g();
        let q = || unsafe { *p };
        q()
    }
}
''')
        self.assertEqual(brief(rows, "location", "kind", "operations")[1:], [
            ("crates/velc-one/src/standalone.rs:5", "unsafe-block", "unsafe fn g"),
            ("crates/velc-one/src/standalone.rs:7", "unsafe-block", "raw deref")])
        self.assertEqual(rows[1]["stated in"], "SAFETY comment")
        self.assertEqual(rows[2]["stated in"], "SAFETY comment of the block around it")

    def test_every_kind_of_item(self):
        rows = one('''
struct S;
unsafe impl Sync for S {}
unsafe trait T { unsafe fn m(&self); }
unsafe impl T for S { unsafe fn m(&self) {} }
unsafe extern "C" { fn malloc(n: usize) -> *mut u8; }
type F = unsafe extern "C" fn(i32);
core::arch::global_asm!(".globl start", "start: ret");
#[unsafe(no_mangle)]
#[unsafe(naked)]
/// # Safety
/// `p` is good.
pub unsafe extern "C" fn e(p: *const u8) { core::arch::naked_asm!("ret") }
''')
        self.assertEqual(brief(rows, "function", "kind", "class"), [
            ("<S as Sync>", "unsafe-impl", "C1"), ("T", "unsafe-trait", "unknown"), ("T::m", "unsafe-fn", "unknown"),
            ("<S as T>", "unsafe-impl", "C1"), ("<S as T>::m", "unsafe-fn", "unknown"), ("-", "unsafe-extern", "D"),
            ("-", "global-asm", "D"), ("e", "unsafe-fn", "D"), ("e", "naked-asm", "D")])
        self.assertEqual(rows[7]["required safety condition"], "`p` is good.")

    def test_unreadable_files_stop_the_tool(self):
        for text in ("fn f( {", "verus! { fn f( { } }", "verus! { fn f() requires { } } }",
                     "macro_rules! m { () => unsafe }"):
            with self.subTest(text), self.assertRaises(SystemExit):
                one(text)

    def test_safe_function_in_macro(self):
        with tempfile.TemporaryDirectory() as root:
            root = pathlib.Path(root)
            path = "safe.rs"
            (root / path).write_text('macro_rules! wrap { ($inner:ident) => { pub fn $inner() { split(); } }; }')
            functions = ledger.scan(root, [path])[path]["functions"]
            self.assertEqual([f["name"] for f in functions], ["$inner"])
            self.assertIn("split", functions[0]["mentions"])

    def test_macro_without_grammar(self):
        rows = one("mac! { a => b => { unsafe { asm!(\"nop\") } } ; ; }\n")
        self.assertEqual(brief(rows, "kind"), [("unsafe-block",), ("asm",)])
        # An unsafe that no construct explains is an error, not a missing row.
        with self.assertRaises(SystemExit):
            one("mac! { a => b => unsafe ; ; }")


class Macros(unittest.TestCase):
    TEXT = '''
macro_rules! load {
    ($name:ident, $m:tt $t:ty) => {
        pub unsafe extern "C" fn $name(p: *$m $t) -> $t { unsafe { *p } }
    };
}
#[cfg(target_arch = "aarch64")]
load!(a, const u8);
#[cfg(target_arch = "aarch64")]
load!(b, const u16);
'''

    def test_body_counts_once_where_it_is_used(self):
        rows = one(self.TEXT)
        self.assertEqual(brief(rows, "function", "kind", "arch"),
                         [("load!::$name", "unsafe-fn", "aarch64"), ("load!::$name", "unsafe-block", "aarch64")])

    def test_same_name_in_another_file(self):
        rows = rows_of({"velc-one/src/standalone.rs": self.TEXT + "mod other;",
                        "velc-one/src/other.rs": "macro_rules! load { () => { 1 } }\nfn f() { load!(); }"})
        self.assertEqual({r["arch"] for r in rows}, {"aarch64"})

    def test_macro_of_a_crate(self):
        lib = 'pub mod m;'
        text = 'macro_rules! hook { () => { core::arch::global_asm!(".weak h", "h: ret"); }; }'
        users = {"velc-one/src/standalone.rs": "use velc_lib::m;\nvelc_lib::hook!();\n#[no_mangle] pub extern \"C\" fn h() {}",
                 "velc-two/src/standalone.rs": "use velc_lib::m;"}
        units = [(n, f"crates/velc-{n}/src/standalone.rs", BOTH) for n in ("one", "two")] + [("velc-lib", "crates/velc-lib/src/lib.rs", BOTH)]
        for mark, context in (("#[macro_export]\n", "shipped"), ("", "unbuilt")):
            rows = rows_of({"velc-lib/src/lib.rs": lib, "velc-lib/src/m.rs": mark + text, **users}, units)
            self.assertEqual([(r["units"], r["context"]) for r in rows if r["kind"] == "global-asm"], [("one" if mark else "-", context)])

    # What velc-base/src/contracts.rs does: the macro of an entry gets the name of the macro that it calls.
    HANDED = '''
macro_rules! linked { ($($name:ident)+) => { $($name! { declare })+ }; }
macro_rules! defined { ($($name:ident)+) => { $($name! { compare })+ }; }
macro_rules! declare { ($name:ident) => { unsafe extern "C" { fn $name(); } }; }
macro_rules! compare { ($name:ident) => { unsafe fn as_agreed() { unsafe { $name() } } }; }
macro_rules! entry { ($side:ident) => { $side! { entry } }; }
linked! { entry }
'''

    def test_macro_by_a_handed_name(self):
        rows = one(self.HANDED)
        self.assertEqual(brief(rows, "kind", "context"),
                         [("unsafe-extern", "shipped"), ("unsafe-fn", "unbuilt"), ("unsafe-block", "unbuilt")])
        rows = one(self.HANDED + "defined! { entry }")
        self.assertEqual({r["context"] for r in rows}, {"shipped"})
        # Another name would take the rows out of every unit.
        with self.assertRaises(SystemExit):
            one(self.HANDED.replace("compare", "check"))

    def test_verus_inside_a_macro(self):
        rows = one('''
macro_rules! word { ($m:ident) => { mod $m { verus! {
    #[verifier::external_body]
    pub fn load() -> (r: u32) ensures r < 5 { unsafe { core::ptr::read(0 as *const u32) } }
} } } }
word!(x);
''')
        self.assertEqual(brief(rows, "function", "kind", "verus"), [
            ("word!::$m::load", "external-body", ledger.BODY), ("word!::$m::load", "unsafe-block", ledger.BODY)])


class Conditions(unittest.TestCase):
    def test_targets_and_contexts(self):
        rows = one('''
fn f(p: *const u8) {
    #[cfg(target_arch = "aarch64")]
    unsafe { p.read(); }
    #[cfg(not(target_arch = "aarch64"))]
    { unsafe { p.read(); } }
    unsafe { p.read(); }
    let x;
    #[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
    x = unsafe { p.read() };
    #[cfg(any(velc_sse2, velc_avx2_max))]
    unsafe { p.read(); }
}
#[cfg(kani)] fn k(p: *const u8) { unsafe { p.read(); } }
#[cfg(all(test, target_arch = "x86_64"))] mod t { fn t(p: *const u8) { unsafe { p.read(); } } }
#[cfg(verus_keep_ghost)] fn g(p: *const u8) { unsafe { p.read(); } }
#[cfg(not(any(test, kani)))] fn n(p: *const u8) { unsafe { p.read(); } }
''')
        self.assertEqual(brief(rows, "arch", "context", "flags"), [
            ("aarch64", "shipped", ""), ("x86_64", "shipped", ""), ("common", "shipped", ""), ("x86_64", "shipped", ""),
            ("common", "shipped", "velc_avx2_max | velc_sse2"), ("common", "kani", ""), ("x86_64", "test", ""),
            ("common", "ghost", ""), ("common", "shipped", "")])

    def test_a_shared_file_counts_once(self):
        shared = "pub fn f(p: *const u8) { unsafe { p.read(); } }\n#[cfg(target_arch = \"x86_64\")] mod deep;\n"
        rows = rows_of({
            "velc-one/src/standalone.rs": '#[path = "../../velc-lib/src/lib.rs"] mod lib;',
            "velc-two/src/standalone.rs": '#[cfg(target_arch = "aarch64")] #[path = "../../velc-lib/src/lib.rs"] mod lib;',
            "velc-lib/src/lib.rs": shared, "velc-lib/src/deep.rs": "fn d(p: *const u8) { unsafe { p.read(); } }",
            "velc-lib/src/alone.rs": "fn d(p: *const u8) { unsafe { p.read(); } }",
        }, [("one", "crates/velc-one/src/standalone.rs", {"x86_64"}), ("two", "crates/velc-two/src/standalone.rs", BOTH)])
        self.assertEqual(brief(rows, "location", "units", "arch", "context"), [
            ("crates/velc-lib/src/alone.rs:1", "-", "common", "unbuilt"),
            ("crates/velc-lib/src/deep.rs:1", "one", "x86_64", "shipped"),
            ("crates/velc-lib/src/lib.rs:1", "one@x86_64 two@aarch64", "common", "shipped")])

    def test_an_import_brings_the_files_of_the_crate(self):
        files = {"velc-lib/src/lib.rs": "pub fn f() {}", "velc-one/src/standalone.rs": "use velc_lib::f;",
                 "velc-two/src/standalone.rs": "fn g() { velc_lib::f() }", "velc-three/src/standalone.rs": "// velc_lib::f\nfn g() {}"}
        units = [(n, f"crates/velc-{n}/src/standalone.rs", BOTH) for n in ("one", "two", "three")] + [("velc-lib", "crates/velc-lib/src/lib.rs", BOTH)]
        with tempfile.TemporaryDirectory() as root:
            root = pathlib.Path(root)
            for name, text in files.items():
                path = root / "crates" / name
                path.parent.mkdir(parents=True)
                path.write_text(text)
            facts = ledger.scan(root, sorted(f"crates/{n}" for n in files))
            for imported, users in ((True, {"velc-lib", "one", "two"}), (False, {"velc-lib"})):
                ways, _ = ledger.reach(facts, units, root, imported=imported)
                self.assertEqual({unit for unit, *_ in ways["crates/velc-lib/src/lib.rs"]}, users)

    def test_an_import_brings_only_the_modules_that_are_named(self):
        files = {"velc-lib/src/lib.rs": "pub mod a; pub mod b; pub mod c; pub mod d; pub use c::deep; pub fn f() {}",
                 "velc-lib/src/a.rs": "use super::b::g; pub fn h() { g() }", "velc-lib/src/b.rs": "// super::d\npub fn g() {}",
                 "velc-lib/src/c.rs": "pub mod deep { }", "velc-lib/src/d.rs": "#[macro_export]\nmacro_rules! mark { () => { } }",
                 "velc-one/src/standalone.rs": "use velc_lib::a::h;", "velc-two/src/standalone.rs": "use velc_lib::deep;",
                 "velc-three/src/standalone.rs": "fn g() { velc_lib::b::g() }", "velc-four/src/standalone.rs": "use velc_lib::{b, f};",
                 "velc-five/src/standalone.rs": "use velc_lib::*;", "velc-six/src/standalone.rs": "use velc_lib as l; fn g() { l::d::x() }",
                 "velc-seven/src/standalone.rs": "velc_lib::mark!();"}
        units = [(n, f"crates/velc-{n}/src/standalone.rs", BOTH) for n in ("one", "two", "three", "four", "five", "six", "seven")]
        units.append(("velc-lib", "crates/velc-lib/src/lib.rs", BOTH))
        with tempfile.TemporaryDirectory() as root:
            root = pathlib.Path(root)
            for name, text in files.items():
                path = root / "crates" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text)
            facts = ledger.scan(root, sorted(f"crates/{n}" for n in files))
            ways, _ = ledger.reach(facts, units, root, imported=True)
        every = {"velc-lib", "four", "five", "six"}
        for module, users in {"lib": {"one", "two", "three", "seven"}, "a": {"one"}, "b": {"one", "three"}, "c": {"two"}, "d": {"seven"}}.items():
            self.assertEqual({unit for unit, *_ in ways[f"crates/velc-lib/src/{module}.rs"]}, every | users, module)

    def test_import_both_files_of_a_target_module(self):
        files = {"velc-lib/src/lib.rs": '#[cfg(target_arch="x86_64")] pub mod env;\n'
                 '#[cfg(target_arch="aarch64")] #[path="arm.rs"] pub mod env;',
                 "velc-lib/src/env.rs": "pub fn f() {}", "velc-lib/src/arm.rs": "pub fn f() {}",
                 "velc-one/src/standalone.rs": "use velc_lib::env;"}
        units = [("one", "crates/velc-one/src/standalone.rs", BOTH), ("velc-lib", "crates/velc-lib/src/lib.rs", BOTH)]
        with tempfile.TemporaryDirectory() as root:
            root = pathlib.Path(root)
            for name, text in files.items():
                path = root / "crates" / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text)
            facts = ledger.scan(root, sorted(f"crates/{n}" for n in files))
            ways, _ = ledger.reach(facts, units, root, imported=True)
        for module, arch in (("env", "x86_64"), ("arm", "aarch64")):
            self.assertEqual([set(ledger.contexts(cfg)[1]) for unit, _, cfg in ways[f"crates/velc-lib/src/{module}.rs"]
                              if unit == "one"], [{arch}])

    def test_a_module_that_the_root_passes_on_comes_alone(self):
        for deep, users in (("pub fn g() {}", {"velc-lib", "two"}), ("pub fn g() { super::h() }", {"velc-lib", "one", "two"})):
            files = {"velc-lib/src/lib.rs": "pub mod a; pub use a::deep;", "velc-lib/src/a.rs": "pub mod deep; pub fn h() {}",
                     "velc-lib/src/a/deep.rs": deep, "velc-one/src/standalone.rs": "use velc_lib::deep;",
                     "velc-two/src/standalone.rs": "use velc_lib::{a, deep};"}
            units = [(n, f"crates/velc-{n}/src/standalone.rs", BOTH) for n in ("one", "two")] + [("velc-lib", "crates/velc-lib/src/lib.rs", BOTH)]
            with tempfile.TemporaryDirectory() as root:
                root = pathlib.Path(root)
                for name, text in files.items():
                    path = root / "crates" / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(text)
                facts = ledger.scan(root, sorted(f"crates/{n}" for n in files))
                ways, _ = ledger.reach(facts, units, root, imported=True)
            self.assertEqual({unit for unit, *_ in ways["crates/velc-lib/src/a.rs"]}, users)
            self.assertEqual(sorted(unit for unit, *_ in ways["crates/velc-lib/src/a/deep.rs"]), ["one", "two", "velc-lib"])

    def test_unknown_cfg_and_missing_module(self):
        with self.assertRaises(SystemExit):
            one("#[cfg(feature = \"x\")] fn f(p: *const u8) { unsafe { p.read(); } }")
        with self.assertRaises(SystemExit):
            one("mod nowhere;")


class Verus(unittest.TestCase):
    def test_status(self):
        rows = one('''
verus! {
#[verifier::external_body]
unsafe fn load(p: *const u8, n: usize, i: usize) -> u8
    requires i < n,
{ unsafe { *p.add(i) } }
#[verifier::external_body]
unsafe fn silent(p: *const u8) -> u8 { unsafe { *p } }
fn proven(p: *const u8) -> (r: u8) ensures true { unsafe { load(p, 2, 1) } }
fn text_only(p: *const u8) -> u8 { unsafe { silent(p) } }
fn assumed(p: *const u8, i: usize) -> u8 { proof { assume(i < 2); } unsafe { load(p, 2, i) } }
proof fn lemma(tracked t: Tracked<int>, x: int) requires x > 0, ensures x > 1 { admit(); }
fn conjure() -> Tracked<int> { Tracked::assume_new() }
#[verifier::exec_allows_no_decreases_clause]
fn turn() { loop { } }
assume_specification [ core::hint::spin_loop ] ();
axiom fn given(x: int) ensures x == x;
}
fn plain(p: *const u8) -> u8 { unsafe { load(p, 2, 1) } }
''')
        found = {(r["function"], r["kind"]): r["verus"] for r in rows}
        self.assertEqual(found, {
            ("load", "external-body"): ledger.BODY, ("load", "unsafe-fn"): ledger.BODY, ("load", "unsafe-block"): ledger.BODY,
            ("silent", "external-body"): ledger.BODY, ("silent", "unsafe-fn"): ledger.BODY, ("silent", "unsafe-block"): ledger.BODY,
            ("proven", "unsafe-block"): ledger.PROVEN, ("text_only", "unsafe-block"): ledger.PARTLY,
            ("assumed", "assume"): ledger.ASSUMED, ("assumed", "unsafe-block"): ledger.PARTLY,
            ("lemma", "admit"): ledger.ASSUMED, ("conjure", "tracked-assume-new"): ledger.ASSUMED,
            ("turn", "no-decreases"): ledger.PROVEN, ("-", "assume-specification"): ledger.ASSUMED,
            ("given", "axiom"): ledger.ASSUMED, ("plain", "unsafe-block"): ledger.UNVERIFIED})


class Operations(unittest.TestCase):
    TEXT = '''
static mut COUNT: u32 = 0;
union U { a: u32, b: f32 }
struct Node { next: *mut Node }
unsafe extern "C" { fn close(fd: i32) -> i32; }
#[unsafe(no_mangle)]
pub unsafe extern "C" fn e(p: *mut u8, i: usize, u: U, run: Option<unsafe extern "C" fn()>) {
    unsafe { p.write(1) };
    unsafe { *p.add(i) = 1 };
    unsafe { COUNT += 1 };
    unsafe { u.b };
    unsafe { close(1) };
    let mut q = p;
    unsafe { q.write(1) };
    q = elsewhere();
    unsafe { q.write(1) };
}
fn inner(p: *mut u8, s: &[u8], n: &Node) {
    unsafe { p.write(1) };
    unsafe { s.get_unchecked(1) };
    unsafe { (*n.next).next };
    unsafe { core::slice::from_raw_parts(p, 1) };
    unsafe { mystery() };
}
'''

    def test_whether_a_proof_is_possible(self):
        rows = one(self.TEXT)
        self.assertEqual([r["provable"].split(",")[0] for r in rows if r["function"] in ("e", "-")], [
            "other: comparison of the declaration with the definition", "boundary: C caller", "boundary: C caller",
            "verus: an index or length", "unknown", "unknown", "unknown", "boundary: C caller", "unknown"])
        rows = one("verus! { unsafe fn g(n: u8) requires n > 0 {} fn f() { unsafe { g(1) } } }\n"
                   'fn h() { unsafe { core::arch::asm!("nop") } }')
        self.assertEqual([r["provable"].split(";")[0] for r in rows if r["kind"] != "asm"],
                         ["verus: proven here"] * 2 + ["boundary: processor or kernel"])

    def test_forwarded_c_contract(self):
        safety = '/// # Safety\n/// Both pointers must be writable.\n'
        rows = rows_of({
            'velc-one/src/standalone.rs': ''.join(
                safety + f'#[unsafe(no_mangle)] unsafe extern "C" fn {name}(p: *mut u8, q: *mut u8) {{ unsafe {{ velc_lib::store({args}) }} }}\n'
                for name, args in [('entry', 'p, q'), ('changed', 'q, p')]),
            'velc-lib/src/lib.rs': safety + 'pub unsafe fn store(p: *mut u8, q: *mut u8) { unsafe { p.write(1) } }',
        }, [('one', 'crates/velc-one/src/standalone.rs', BOTH), ('velc-lib', 'crates/velc-lib/src/lib.rs', BOTH)])
        ledger.contracts(rows)
        self.assertEqual({r['function']: (r['class'], r['provable'].split(':')[0]) for r in rows if r['kind'] == 'unsafe-block'},
                         {'entry': ('D', 'boundary'), 'changed': ('unknown', 'unknown'), 'store': ('D', 'boundary')})

    def test_refuse_forwarded_c_contract(self):
        safety = '/// # Safety\n/// p must be writable.\n'
        entry = safety + '''#[unsafe(no_mangle)]
unsafe extern "C" fn entry(p: *mut u8, q: *mut u8) { unsafe { store(p, q) } }
'''
        store = safety + 'unsafe fn store(p: *mut u8, q: *mut u8) { unsafe { p.write(1) } }'
        for case, target in {
            'swapped formals': store.replace('p: *mut u8, q:', 'q: *mut u8, p:'),
            'renamed formal': store.replace('q:', 'other:'),
            'different type': store.replace('q: *mut', 'q: *const'),
            'different condition': store.replace('p must', 'q must'),
            'missing condition': store.removeprefix(safety),
            'external body': 'verus! { #[verifier::external_body]\n' + store + ' }',
            'external': 'verus! { #[verifier::external]\n' + store + ' }',
            'no obligations': store.replace('unsafe { p.write(1) }', ''),
            'unknown block': store.replace('unsafe {', 'unsafe { mystery(q) }; unsafe {'),
            'unknown in same block': store.replace('p.write', 'mystery(q); p.write'),
            'unknown nested block': store.replace('p.write', 'unsafe { mystery(q) }; p.write'),
            'unresolved method': store.replace('p.write', 'q.mystery(); p.write'),
            'assumption': 'verus! { ' + store.replace('unsafe {', 'proof { assume(true); } unsafe {') + ' }',
        }.items():
            with self.subTest(case):
                rows = one(entry + target)
                ledger.contracts(rows)
                affected = [r for r in rows if r['kind'] == 'unsafe-block' or
                            r['kind'] == 'unsafe-fn' and r['function'] == 'store']
                self.assertGreaterEqual(len(affected), 2)
                self.assertTrue(all(r['class'] == 'unknown' for r in affected), brief(affected, 'function', 'class', 'basis'))

    def test_kernel_rule_cannot_rescue_a_rejected_forward(self):
        safety = '/// # Safety\n/// The operation is valid.\n'
        entry = safety + '#[unsafe(no_mangle)] unsafe extern "C" fn entry(n: usize) { unsafe { go(n) } }\n'
        body = safety + 'unsafe fn go(n: usize) { unsafe { core::arch::asm!("svc 0") } }'
        for target, expected in ((body, 'D'), (body.replace('valid', 'permitted'), 'unknown'),
                                 ('verus! { #[verifier::external_body]\n' + body + ' }', 'unknown')):
            with self.subTest(target):
                rows = one(entry + target)
                ledger.contracts(rows)
                self.assertEqual([r['class'] for r in rows if r['function'] == 'entry' and r['kind'] == 'unsafe-block'], [expected])

    def test_changed_actuals_and_extra_calls(self):
        safety = '/// # Safety\n/// p must be writable.\n'
        store = safety + 'unsafe fn store(p: *mut u8, q: *mut u8) { unsafe { p.write(1) } }\n'
        for call in ('store(q, p)', 'store(p, p)', 'store(p.add(1), q)', 'store(p, q); store(p, q)'):
            with self.subTest(call):
                rows = one(store + safety + '#[unsafe(no_mangle)] unsafe extern "C" fn entry(p: *mut u8, q: *mut u8) '
                           + '{ unsafe { ' + call + ' } }')
                ledger.contracts(rows)
                self.assertEqual(brief([r for r in rows if r['kind'] == 'unsafe-block'], 'class'), [('unknown',)] * 2)

    def test_functions_of_velc(self):
        rows = rows_of({"velc-one/src/standalone.rs": '''
unsafe extern "C" { fn log(x: f64) -> f64; fn text(p: *const u8) -> i32; fn free(n: usize); fn odd(n: i32); fn __errno_location() -> *mut i32; }
core::arch::global_asm!(".set odd, log");
fn f(p: *const u8) {
    unsafe { log(1.0) };
    unsafe { text(p) };
    unsafe { free(1) };
    unsafe { odd(1) };
    unsafe { __errno_location().write(1) };
    unsafe { __errno_location().add(1).write(1) };
}''', "velc-two/src/standalone.rs": '''
#[unsafe(no_mangle)] pub extern "C" fn log(x: f64) -> f64 { x }
#[unsafe(no_mangle)] pub extern "C" fn text(p: *const u8) -> i32 { 0 }
#[unsafe(no_mangle)] pub unsafe extern "C" fn free(n: usize) {}
#[unsafe(no_mangle)] pub extern "C" fn __errno_location() -> *mut i32 { slot() }
'''}, UNITS)
        self.assertEqual([r["class"] for r in rows if r["function"] == "f"], ["B", "unknown", "unknown", "unknown", "B", "unknown"])

    def test_safe_declarations_of_c_symbols(self):
        text = 'unsafe extern "C" { %sfn log(x: f64) -> f64; %sstatic TABLE: u8; } fn f() { unsafe { log(1.0) }; }'
        plain, safe = (rows_of({"velc-one/src/standalone.rs": text % (w, w)}) for w in ("", "safe "))
        declared = [brief([r for r in rows if r["kind"] == "unsafe-extern"], "operations") for rows in (plain, safe)]
        self.assertEqual(declared[0], declared[1])
        self.assertIn("log", declared[0][0][0])
        self.assertIn("TABLE", declared[0][0][0])

    def test_contracts_of_vstd(self):
        rows = one("verus! { fn f(p: *mut u8) { unsafe { NonNull::new_unchecked(p) }; unsafe { hint::unreachable_unchecked() } } }")
        self.assertEqual(brief(rows, "verus"), [(ledger.PROVEN,), (ledger.PARTLY,)])

    def test_names_and_classes(self):
        rows = [r for r in one(self.TEXT) if r["kind"] == "unsafe-block"]
        self.assertEqual(brief(rows, "operations", "class"), [
            ("raw write", "D"), ("raw deref; ptr arithmetic", "A+D"), ("static mut COUNT", "C1"), ("union read", "unknown"),
            ("C symbol close", "unknown"), ("raw write", "D"), ("raw write", "unknown"),
            ("raw write", "unknown"), ("unchecked index", "A"), ("raw deref", "unknown"), ("slice from raw", "unknown"),
            ("call mystery", "unknown")])


class Annotations(unittest.TestCase):
    TEXT = "fn f(p: *mut u8) {\n    let n = 1;\n    unsafe { p.write(n) }\n}\n"

    def note(self, row, **changed):
        fields = {"key": row["key"], "function digest": row["_digest"], "class": "B", "provable": "verus: a reason", "external input": "file", "verus": "",
                  "confidence": "high", "decided by": "reading", "basis": "a reason", **changed}
        return HEAD + "\t".join(fields[c] for c in ledger.NOTE_COLUMNS) + "\n"

    def test_a_key_does_not_depend_on_the_line(self):
        note = self.note(one(self.TEXT)[0])
        rows = one("\n\n// moved\n" + self.TEXT)
        ledger.annotate(rows, note)
        self.assertEqual(brief(rows, "class", "decided by", "external input"), [("B", "reading", "file")])

    def test_stale_notes_are_errors(self):
        note = self.note(one(self.TEXT)[0])
        for changed in (self.TEXT.replace("write(n)", "write(2)"), self.TEXT.replace("n = 1", "n = 3"), "fn g() {}\n"):
            with self.subTest(changed), self.assertRaisesRegex(SystemExit, "stale"):
                ledger.annotate(one(changed), note)

    def test_wrong_notes_are_errors(self):
        rows = one(self.TEXT)
        for changed in ({"class": "E"}, {"provable": "maybe: x"}, {"provable": "boundary"}, {"basis": ""}, {"decided by": "machine"}, {"verus": ledger.PROVEN}):
            with self.subTest(changed), self.assertRaises(SystemExit):
                ledger.annotate(one(self.TEXT), self.note(rows[0], **changed))
        note = self.note(rows[0])
        with self.assertRaisesRegex(SystemExit, "twice"):
            ledger.annotate(rows, note + note.splitlines()[1] + "\n")

    def test_forward_respects_a_body_reading(self):
        safety = '/// # Safety\n/// p must be writable.\n'
        source = (safety + '#[unsafe(no_mangle)] unsafe extern "C" fn entry(p: *mut u8) { unsafe { store(p) } }\n'
                  + safety + 'unsafe fn store(p: *mut u8) { unsafe { p.write(1) }; unsafe { other(p) } }')
        for decision in ('unknown', 'D'):
            with self.subTest(decision):
                rows = one(source)
                other = next(r for r in rows if r['operations'] == 'call other')
                why = 'unknown' if decision == 'unknown' else 'boundary: C caller'
                ledger.annotate(rows, self.note(other, **{'class': decision, 'provable': why}))
                ledger.contracts(rows)
                self.assertEqual([r['class'] for r in rows if r['kind'] == 'unsafe-block'], [decision] * 3)
                self.assertEqual(other['decided by'], 'reading')

    def test_numeric_forward_needs_a_current_reading(self):
        args = 'op, a, b, c, d, e, f'
        params = ', '.join(name + ': usize' for name in args.split(', '))
        source = f'''/// # Safety
/// Valid arguments; tolerate cancellation.
#[unsafe(no_mangle)] unsafe extern "C" fn entry({params}) {{ unsafe {{ point({args}) }} }}
/// # Safety
/// Valid arguments; cancellation may abandon the frame.
unsafe fn point({params}) {{ unsafe {{ core::arch::asm!("nop") }} }}
'''

        def call(rows):
            return next(r for r in rows if r['function'] == 'entry' and r['kind'] == 'unsafe-block')

        rows = one(source)
        ledger.contracts(rows)
        self.assertEqual(call(rows)['class'], 'unknown')
        note = self.note(call(rows), **{'class': 'D', 'provable': 'boundary: C caller'})
        ledger.annotate(rows, note)
        self.assertEqual(call(rows)['class'], 'D')
        changed = one(source.replace('; tolerate cancellation', ''))
        ledger.contracts(changed)
        self.assertEqual(call(changed)['class'], 'unknown')
        with self.assertRaisesRegex(SystemExit, 'stale'):
            ledger.annotate(changed, note)

    def test_a_function_that_only_makes_a_system_call_is_the_boundary(self):
        kernel = 'unsafe fn go(n: usize) { unsafe { core::arch::asm!("svc 0", in("x8") n) } }\n'
        for body, expected in ((kernel, "D"), (kernel.replace("svc 0", "nop"), "unknown")):
            rows = one(body + "fn user() { unsafe { go(1) } }")
            self.assertEqual([r["class"] for r in rows if r["function"] == "user"], [expected])

    # What velc-base does: the number is translated, and then the call that was handed over runs.
    WRAPPER = '''
unsafe fn native(n: usize) { unsafe { core::arch::asm!("svc 0", in("x8") n) } }
unsafe fn through(run: impl Fn(usize), n: usize) { run(n + 1) }
unsafe fn go(n: usize) { unsafe { through(|n| native(n), n) } }
fn user() { unsafe { go(1) } }
fn mixed() { unsafe { core::arch::asm!("svc 0"); go(1) } }
'''

    def users(self, text, notes=""):
        return [(r["class"], r["provable"].split(";")[0]) for r in one(text, notes) if r["function"] in ("user", "mixed") and r["kind"] == "unsafe-block"]

    def test_a_wrapper_is_the_boundary_by_reading(self):
        kernel, unknown = [("D", "boundary: kernel"), ("D", "boundary: processor or kernel")], [("unknown", "unknown")] * 2
        row = next(r for r in one(self.WRAPPER) if r["function"] == "through")
        note = self.note(row, **{"class": "D", "provable": "boundary: kernel"})
        self.assertEqual(self.users(self.WRAPPER, note), kernel)
        self.assertEqual(self.users(self.WRAPPER), unknown)
        self.assertEqual(self.users(self.WRAPPER, self.note(row, **{"class": "D", "provable": "boundary: kernel; I3"})), unknown)
        # The call stays visible.
        self.assertEqual([r["operations"] for r in one(self.WRAPPER, note) if r["function"] == "mixed"][0], "asm syscall; unsafe fn go")
        read = "unsafe { (n as *const u8).read() }; "
        for what, text in (("a changed body", self.WRAPPER.replace("n + 1", "n + 2")),
                           ("a block in it", self.WRAPPER.replace("run(n + 1)", read + "run(n + 1)")),
                           ("another block above it", self.WRAPPER.replace("{ through(", "{ mystery(n) }; unsafe { through("))):
            with self.subTest(what):
                self.assertNotEqual(text, self.WRAPPER)
                self.assertEqual(self.users(text, note), unknown)

    def test_reading_what_the_kernel_wrote_is_no_system_call(self):
        """Such a place is `boundary: kernel` too, but a call of it reads memory."""
        text = "unsafe fn go(p: *const u8) { unsafe { p.read() } }\nfn user() { unsafe { go(P) } }"
        said = {"class": "D", "provable": "boundary: kernel"}
        notes = HEAD + "".join(self.note(r, **said).removeprefix(HEAD) for r in one(text) if r["function"] == "go")
        self.assertEqual(len(notes.splitlines()), 3)
        self.assertEqual(self.users(text, notes), [("unknown", "unknown")])

    def test_a_crate_does_not_see_the_units_that_import_it(self):
        """A type of the same name in such a unit has no part in what the crate calls."""
        crate = ("pub struct Text;\nimpl Text { pub unsafe fn bytes(p: *const u8) { unsafe { mystery(p) } } }\n"
                 "pub fn measured() { unsafe { Text::bytes(P); core::arch::asm!(\"nop\") } }")
        unit = "use velc_two::measured;\nstruct Text;\nimpl Text { fn bytes(p: *const u8) {} }\nfn user() { measured() }"
        rows = rows_of({"velc-one/src/standalone.rs": unit, "velc-two/src/lib.rs": crate},
                       [("one", "crates/velc-one/src/standalone.rs", BOTH), ("velc-two", "crates/velc-two/src/lib.rs", BOTH)])
        found = [r for r in rows if r["function"] == "measured" and r["kind"] == "unsafe-block"]
        self.assertEqual([r["operations"] for r in found], ["unsafe fn Text::bytes; asm"])

    def test_a_local_type_is_not_its_namesake_in_another_module(self):
        local = """
mod other;
verus! {
struct Text;
impl Text { unsafe fn bytes(n: usize) requires n > 0 {} }
fn measured() { unsafe { Text::bytes(1); } }
}
"""
        for method in ("spec fn bytes(self) -> bool { true }", "fn bytes(n: usize) {}"):
            other = "verus! { struct Text; impl Text { " + method + " } }"
            rows = rows_of({"velc-one/src/standalone.rs": local, "velc-one/src/other.rs": other})
            blocks = [r for r in rows if r["kind"] == "unsafe-block" and r["function"] == "measured"]
            self.assertEqual(brief(blocks, "operations", "verus"), [("unsafe fn Text::bytes", ledger.PROVEN)])

    def test_all_definitions_of_a_wrapper_have_to_be_one(self):
        good = 'unsafe fn go(n: usize) { unsafe { core::arch::asm!("svc 0", in("x8") n) } }\n'
        both = '#[cfg(target_arch = "aarch64")]\n' + good + '#[cfg(target_arch = "x86_64")]\n'
        self.assertEqual(self.users(both + good + "fn user() { unsafe { go(1) } }"), [("D", "boundary: kernel")])
        self.assertEqual(self.users(both + "unsafe fn go(n: usize) { unsafe { mystery(n) } }\nfn user() { unsafe { go(1) } }"), [("unknown", "unknown")])

    def test_an_internal_contract_follows_its_judged_body(self):
        def contract(rows):
            ledger.contracts(rows)
            return [(r["class"], r["confidence"]) for r in rows if r["kind"] == "unsafe-fn"]
        text = "unsafe fn f(p: *mut u8) { unsafe { p.write(1) } }"
        self.assertEqual(contract(one(text)), [("unknown", "-")])
        rows = one(text)
        block = next(r for r in rows if r["kind"] == "unsafe-block")
        ledger.annotate(rows, self.note(block))
        self.assertEqual(contract(rows), [(block["class"], "medium")])
        # An empty body and a C entry say nothing of this kind.
        self.assertEqual(contract(one("unsafe fn f() {}")), [("unknown", "-")])

    def test_equal_places_get_different_keys(self):
        rows = one("fn f(p: *mut u8) { unsafe { p.write(1) }; unsafe { p.write(1) }; }")
        self.assertEqual(rows[1]["key"], rows[0]["key"] + "~2")

    def test_the_table_is_reproducible(self):
        """Not even the order of Python's sets may show."""
        code = ("import sys; sys.path.insert(0, sys.argv[1]); import test, ledger; "
                "print(ledger.table(test.rows_of(test.MANY, test.UNITS)))")
        out = [subprocess.run([sys.executable, "-c", code, str(pathlib.Path(__file__).parent)], check=True, text=True,
                              capture_output=True, env={**os.environ, "PYTHONHASHSEED": seed}).stdout for seed in "1234"]
        self.assertGreater(len(out[0].splitlines()), 20)
        self.assertEqual(len(set(out)), 1)

    def test_no_definition_is_picked_if_several_fit(self):
        user = [r for r in rows_of(MANY, UNITS) if r["function"] == "user" and "user.rs" in r["location"]]
        self.assertEqual(brief(user, "operations"), [("unsafe fn same",)])
        stated = "verus! { pub unsafe fn g(n: u8) requires n > 0 {} }"
        call = "verus! { fn user() { unsafe { g(1) } } }"
        for other, status in (("", ledger.PROVEN), ("pub unsafe fn g(n: u8) {}", ledger.PARTLY)):
            files = {"velc-one/src/standalone.rs": "mod a; mod b; mod c;", "velc-one/src/a.rs": stated,
                     "velc-one/src/b.rs": other, "velc-one/src/c.rs": call}
            user = [r for r in rows_of(files) if r["function"] == "user"]
            self.assertEqual(brief(user, "verus"), [(status,)])
            # An import tells which one it is.
            files["velc-one/src/c.rs"] = "use super::a::{g, h};\n" + call
            user = [r for r in rows_of(files) if r["function"] == "user"]
            self.assertEqual(brief(user, "verus"), [(ledger.PROVEN,)])


# `same` has six definitions, one of which the row of `user` names.
MANY = {
    "velc-one/src/standalone.rs": "mod a; mod b; mod c; mod d; mod e; mod f; mod user;\n" + Operations.TEXT + Macros.TEXT,
    **{f"velc-one/src/{m}.rs": f'unsafe extern "C" {{ #[link_name = "same_{m}"] pub fn same(); }}' for m in "abcdef"},
    "velc-one/src/user.rs": "fn user() { unsafe { same() } }",
    "velc-two/src/standalone.rs": '#[path = "../../velc-one/src/a.rs"] mod a; pub fn same() {} fn user() { unsafe { same() } }',
}
UNITS = [("one", "crates/velc-one/src/standalone.rs", BOTH), ("two", "crates/velc-two/src/standalone.rs", BOTH)]


class Checks(unittest.TestCase):
    HEAD = "\t".join(ledger.CHECK_COLUMNS) + "\n"
    FILE = "crates/velc-one/src/standalone.rs"
    TEXT = "fn safe() {}\nfn f(p: *const u8) -> u8 { unsafe { *p } }\n"

    def join(self, *lines):
        with tempfile.TemporaryDirectory() as root:
            root = pathlib.Path(root)
            (root / self.FILE).parent.mkdir(parents=True)
            (root / self.FILE).write_text(self.TEXT)
            facts = ledger.scan(root, [self.FILE])
            rows = ledger.ledger(facts, [("one", self.FILE, BOTH)], root)
        return rows, ledger.checks(rows, facts, {"t.tsv": self.HEAD + "".join(f"{self.FILE}:" + "\t".join(l) + "\n" for l in lines)})

    def test_join(self):
        rows, found = self.join(("f", "pbt", "b", "ok", ""), ("f", "pbt", "a", "ok", ""), ("f", "fuzz", "x", "found", "crash"),
                                ("safe", "mutation", "m", "survived", ""))
        self.assertEqual(brief(rows, "checked by", "verus"), [("fuzz: x (found); pbt: a, b", "unverified")])
        self.assertIn("| pbt | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 1 |", ledger.check_table(rows, found))
        self.assertIn("| mutation | 0 | 0 | 1 | 0 | 0 | 0 | 1 | 0 |", ledger.check_table(rows, found))

    def test_what_did_not_run_checks_nothing(self):
        self.assertEqual(brief(self.join(("f", "pbt", "", "not-executable", "ghost only"))[0], "checked by"), [("",)])

    def test_wrong_lines(self):
        for line in (("gone", "pbt", "a", "ok", ""), ("f", "pbt", "a", "fine", ""), ("f", "pbt", "", "ok", ""),
                     ("f", "pbt", "", "not-executable", ""), ("f", "pbt", "a", "ok")):
            with self.subTest(line), self.assertRaises(SystemExit):
                self.join(line)
        with self.assertRaises(SystemExit):
            self.join(("f", "pbt", "a", "ok", ""), ("f", "pbt", "a", "ok", ""))

if __name__ == "__main__":
    unittest.main()
