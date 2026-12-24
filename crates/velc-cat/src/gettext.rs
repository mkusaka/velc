//! Bound-directory GNU MO messages, selected by the name of a locale category.
use super::{__errno_location, Stat, close, fstat, open, read};
use core::{
    ffi::{CStr, c_char, c_void},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use vstd::prelude::*;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    /// Null in the C locale. Equal names share one permanent pointer.
    fn __velc_locale_name(category: i32) -> *const c_char;
}
const LIMIT: usize = 16 * 1024 * 1024;
const CATEGORIES: [&[u8]; 6] = [
    b"LC_CTYPE",
    b"LC_NUMERIC",
    b"LC_TIME",
    b"LC_COLLATE",
    b"LC_MONETARY",
    b"LC_MESSAGES",
];
#[unsafe(export_name = "__velc_gettext_lock")]
static LOCK: AtomicBool = AtomicBool::new(false);
core::arch::global_asm!(".hidden __velc_gettext_lock");
struct Gate;
impl Gate {
    fn lock() -> Self {
        while LOCK
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        Self
    }
}
impl Drop for Gate {
    #[inline(always)]
    fn drop(&mut self) {
        LOCK.store(false, Ordering::Release);
    }
}
/// Close the lock for fork (-1), then open it in the parent (0) or child (1).
#[unsafe(no_mangle)]
extern "C" fn __velc_gettext_fork_gate(phase: i32) {
    let gate = if phase < 0 { Gate::lock() } else { Gate };
    if phase < 0 {
        core::mem::forget(gate);
    }
}
core::arch::global_asm!(".hidden __velc_gettext_fork_gate");
struct Binding {
    prev: *mut Binding,
    name: &'static CStr,
    dir: &'static CStr,
    catalogs: *mut Catalog,
    active: bool,
}
/// One loaded message file. Locale names are compared by their pointer.
struct Catalog {
    next: *mut Catalog,
    locale: *const c_char,
    category: usize,
    mo: &'static [u8],
}
static mut HEAD: *mut Binding = null_mut();
fn err(e: i32) {
    unsafe {
        __errno_location().write(e);
    }
}
// Match the pinned lazy archive fallback: the separately owned strong
// textdomain body overrides this only when that member is also linked.
unsafe extern "C" {
    fn __gettextdomain() -> *mut c_char;
}
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".pushsection .text.__gettextdomain,\"ax\"",
    ".weak __gettextdomain",
    ".hidden __gettextdomain",
    ".type __gettextdomain,@function",
    "__gettextdomain:",
    "lea rax,[rip+.Lvelc_default_gettext_domain]",
    "ret",
    ".size __gettextdomain,.-__gettextdomain",
    ".popsection",
    ".pushsection .rodata",
    ".Lvelc_default_gettext_domain:",
    ".asciz \"messages\"",
    ".popsection",
);
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    ".pushsection .text.__gettextdomain,\"ax\"",
    ".weak __gettextdomain",
    ".hidden __gettextdomain",
    ".type __gettextdomain,%function",
    "__gettextdomain:",
    "adrp x0,.Lvelc_default_gettext_domain",
    "add x0,x0,:lo12:.Lvelc_default_gettext_domain",
    "ret",
    ".size __gettextdomain,.-__gettextdomain",
    ".popsection",
    ".pushsection .rodata",
    ".Lvelc_default_gettext_domain:",
    ".asciz \"messages\"",
    ".popsection",
);
unsafe fn get<'a>(p: *const c_char) -> &'a CStr {
    unsafe { CStr::from_ptr(p) }
}
fn saved(s: &CStr) -> Option<&'static CStr> {
    let b = s.to_bytes_with_nul();
    let p = unsafe { malloc(b.len()) }.cast::<u8>();
    if p.is_null() {
        return None;
    }
    unsafe {
        core::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        Some(CStr::from_ptr(p.cast()))
    }
}
fn binding(k: &CStr) -> *mut Binding {
    let mut p = unsafe { HEAD };
    while !p.is_null() {
        if unsafe { (*p).active && (*p).name == k } {
            return p;
        }
        p = unsafe { (*p).prev };
    }
    p
}
#[unsafe(no_mangle)]
unsafe extern "C" fn bindtextdomain(k: *const c_char, d: *const c_char) -> *mut c_char {
    if k.is_null() {
        return null_mut();
    }
    let k = unsafe { get(k) };
    let _lock = Gate::lock();
    let p = binding(k);
    if d.is_null() {
        return if p.is_null() {
            null_mut()
        } else {
            unsafe { (*p).dir.as_ptr().cast_mut() }
        };
    }
    let d = unsafe { get(d) };
    if k.to_bytes().len() > 255 || d.to_bytes().len() >= 4096 {
        err(22);
        return null_mut();
    }
    if !p.is_null() && unsafe { (*p).dir } == d {
        return unsafe { (*p).dir.as_ptr().cast_mut() };
    }
    // Re-select existing immutable binding and its previously loaded catalog.
    let mut p = unsafe { HEAD };
    while !p.is_null() {
        if unsafe { (*p).name == k && (*p).dir == d } {
            activate(k, p);
            return unsafe { (*p).dir.as_ptr().cast_mut() };
        }
        p = unsafe { (*p).prev };
    }
    let Some(name) = saved(k) else {
        return null_mut();
    };
    let Some(dir) = saved(d) else {
        unsafe {
            free(name.as_ptr().cast_mut().cast());
        }
        return null_mut();
    };
    let r = publish(name, dir);
    if r.is_null() {
        unsafe {
            free(name.as_ptr().cast_mut().cast());
            free(dir.as_ptr().cast_mut().cast());
        }
    }
    r
}
fn activate(k: &CStr, selected: *mut Binding) {
    let mut p = unsafe { HEAD };
    while !p.is_null() {
        if unsafe { (*p).name } == k {
            unsafe {
                (*p).active = p == selected;
            }
        }
        p = unsafe { (*p).prev };
    }
}
fn publish(name: &'static CStr, dir: &'static CStr) -> *mut c_char {
    let p = unsafe { malloc(size_of::<Binding>()) }.cast::<Binding>();
    if p.is_null() {
        return null_mut();
    }
    unsafe {
        p.write(Binding {
            prev: HEAD,
            name,
            dir,
            catalogs: null_mut(),
            active: true,
        });
        HEAD = p;
    }
    activate(name, p);
    dir.as_ptr().cast_mut()
}
#[unsafe(no_mangle)]
unsafe extern "C" fn bind_textdomain_codeset(_k: *const c_char, c: *const c_char) -> *mut c_char {
    if !c.is_null() && !unsafe { get(c) }.to_bytes().eq_ignore_ascii_case(b"UTF-8") {
        err(22);
        return null_mut();
    }
    c"UTF-8".as_ptr().cast_mut()
}
verus! {
fn delivery_category(cat:i32)->(r:bool) ensures r==(0<=cat<=5) {(0..=5).contains(&cat)}
/// The next, less specific locale name to try: first without the modifier,
/// then without the territory, then without both.
fn fallback_name(language:usize,name:usize,modifier:bool,has_modifier:bool)->(r:Option<(usize,bool)>)
    requires language<=name
    ensures r==if modifier&&has_modifier {Some((name,false))}
        else if language<name {Some((language,true))} else {None}
{
    if modifier&&has_modifier {Some((name,false))}
    else if language<name {Some((language,true))} else {None}
}
fn singular(n:u64)->(r:bool) ensures r==(n==1) {n==1}
fn index_ok(which:u64,total:u64)->(r:bool)
    ensures r==(which<total),
{which<total}
fn choose(fallback:bool,left:u64,right:u64)->(r:u64)
    ensures r==if fallback {left}else{right},
{if fallback{left}else{right}}
#[allow(clippy::manual_checked_ops)]
fn binary(op:u8,a:u64,b:u64)->(r:Option<u64>)
    ensures r==match op {
      1=>Some((a!=0||b!=0) as u64),2=>Some((a!=0&&b!=0) as u64),3=>Some((a==b) as u64),
      4=>Some((a!=b) as u64),5=>Some((a<b) as u64),6=>Some((a<=b) as u64),
      7=>Some((a>b) as u64),8=>Some((a>=b) as u64),9=>Some(a.wrapping_add(b)),
      10=>Some(a.wrapping_sub(b)),11=>Some(a.wrapping_mul(b)),
      12=>if b!=0{Some(a%b)}else{None},13=>if b!=0{Some(a/b)}else{None},_=>None,
    },
{
    match op{
      1=>Some((a!=0||b!=0) as u64),2=>Some((a!=0&&b!=0) as u64),3=>Some((a==b) as u64),
      4=>Some((a!=b) as u64),5=>Some((a<b) as u64),6=>Some((a<=b) as u64),
      7=>Some((a>b) as u64),8=>Some((a>=b) as u64),9=>Some(a.wrapping_add(b)),
      10=>Some(a.wrapping_sub(b)),11=>Some(a.wrapping_mul(b)),
      12=>if b!=0{Some(a%b)}else{None},13=>if b!=0{Some(a/b)}else{None},_=>None,
    }
}
}
unsafe extern "C" {
    fn __velc_mo_valid(data: *const u8, size: usize) -> bool;
    fn __velc_mo_translation(
        data: *const u8,
        size: usize,
        key: *const u8,
        key_size: usize,
        out: *mut usize,
    ) -> *const u8;
}
fn translation<'a>(data: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let mut size = 0;
    let ptr = unsafe {
        __velc_mo_translation(
            data.as_ptr(),
            data.len(),
            key.as_ptr(),
            key.len(),
            &mut size,
        )
    };
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { core::slice::from_raw_parts(ptr, size) })
    }
}
fn position(s: &[u8], byte: u8) -> usize {
    s.iter().position(|&x| x == byte).unwrap_or(s.len())
}
fn open_catalog(parts: &[&[u8]]) -> Option<&'static [u8]> {
    let mut path = [0u8; 4400];
    let mut at = 0;
    for x in parts {
        let end = at + x.len();
        path.get_mut(at..end)?.copy_from_slice(x);
        at = end;
    }
    let fd = unsafe { open(path.as_ptr().cast(), 0x80800) };
    if fd < 0 {
        return None;
    }
    let r = read_file(fd);
    unsafe {
        close(fd);
    }
    r
}
/// DIR/LANGUAGE[_TERRITORY][@MODIFIER]/CATEGORY/DOMAIN.mo without a charset.
#[allow(clippy::manual_contains)]
fn load(dir: &CStr, k: &CStr, locale: &[u8], category: usize) -> Option<&'static [u8]> {
    if k.to_bytes().iter().any(|&x| x == b'/') || k.to_bytes() == b"." || k.to_bytes() == b".." {
        return None;
    }
    let category = CATEGORIES.get(category)?;
    let (name, modifier) = locale.split_at_checked(position(locale, b'@'))?;
    let mut name = name.get(..position(name, b'.'))?;
    let mut with = true;
    loop {
        let tail = if with { modifier } else { &[] };
        let file = open_catalog(&[
            dir.to_bytes(),
            b"/",
            name,
            tail,
            b"/",
            category,
            b"/",
            k.to_bytes(),
            b".mo",
        ]);
        if file.is_some() {
            return file;
        }
        let language = position(name, b'_');
        let (length, next) = fallback_name(language, name.len(), with, !modifier.is_empty())?;
        name = name.get(..length)?;
        with = next;
    }
}
/// The catalogue of a binding for one locale name, loaded at first use. A
/// missing file is looked for again by the next call.
fn catalog(o: &mut Binding, locale: *const c_char, category: usize) -> Option<&'static [u8]> {
    let mut p = o.catalogs;
    while !p.is_null() {
        let c = unsafe { &*p };
        if core::ptr::eq(c.locale, locale) && c.category == category {
            return Some(c.mo);
        }
        p = c.next;
    }
    let mo = load(o.dir, o.name, unsafe { get(locale) }.to_bytes(), category)?;
    let p = unsafe { malloc(size_of::<Catalog>()) }.cast::<Catalog>();
    if p.is_null() {
        unsafe { free(mo.as_ptr().cast_mut().cast()) };
        return None;
    }
    unsafe {
        p.write(Catalog {
            next: o.catalogs,
            locale,
            category,
            mo,
        });
    }
    o.catalogs = p;
    Some(mo)
}
fn read_file(fd: i32) -> Option<&'static [u8]> {
    let mut s = core::mem::MaybeUninit::<Stat>::uninit();
    if unsafe { fstat(fd, s.as_mut_ptr()) } < 0 {
        return None;
    }
    let s = unsafe { s.assume_init() };
    if s.mode & 0xf000 != 0x8000 || s.len < 28 || s.len as usize > LIMIT {
        return None;
    }
    let n = s.len as usize;
    let p = unsafe { malloc(n) }.cast::<u8>();
    if p.is_null() {
        return None;
    }
    let mut at = 0;
    while at < n {
        let count = unsafe { read(fd, p.add(at).cast(), n - at) };
        if count < 0 && unsafe { __errno_location().read() } == 4 {
            continue;
        }
        if count <= 0 || count as usize > n - at {
            unsafe {
                free(p.cast());
            }
            return None;
        }
        at += count as usize;
    }
    let b = unsafe { core::slice::from_raw_parts(p, n) };
    if !unsafe { __velc_mo_valid(b.as_ptr(), b.len()) } {
        unsafe {
            free(p.cast());
        }
        return None;
    }
    Some(b)
}
struct Expr<'a> {
    s: &'a [u8],
    n: u64,
    budget: u16,
}
const OPS: [(&[u8], u8, u8); 13] = [
    (b"||", 1, 1),
    (b"&&", 2, 2),
    (b"==", 3, 3),
    (b"!=", 4, 3),
    (b"<=", 6, 4),
    (b">=", 8, 4),
    (b"<", 5, 4),
    (b">", 7, 4),
    (b"+", 9, 5),
    (b"-", 10, 5),
    (b"*", 11, 6),
    (b"%", 12, 6),
    (b"/", 13, 6),
];
impl Expr<'_> {
    fn ws(&mut self) {
        self.s = self.s.trim_ascii_start();
    }
    fn take(&mut self, b: u8) -> bool {
        self.ws();
        if let Some(t) = self.s.strip_prefix(&[b]) {
            self.s = t;
            true
        } else {
            false
        }
    }
    fn decimal(&mut self) -> Option<u64> {
        self.ws();
        let mut v = 0u64;
        let mut any = false;
        while let Some((&b, t)) = self.s.split_first() {
            if !b.is_ascii_digit() {
                break;
            }
            any = true;
            self.s = t;
            v = v.checked_mul(10)?.checked_add(u64::from(b - b'0'))?;
        }
        any.then_some(v)
    }
    fn expr(&mut self, min: u8, depth: u8, eval: bool) -> Option<u64> {
        if depth == 0 || self.budget == 0 {
            return None;
        }
        self.budget -= 1;
        let d = depth - 1;
        let mut a = if self.take(b'!') {
            u64::from(self.expr(7, d, eval)? == 0)
        } else if self.take(b'(') {
            let x = self.expr(0, d, eval)?;
            if !self.take(b')') {
                return None;
            }
            x
        } else if self.take(b'n') {
            self.n
        } else {
            self.decimal()?
        };
        loop {
            self.ws();
            let mut selected = None;
            for (name, op, precedence) in OPS {
                if let Some(after) = self.s.strip_prefix(name) {
                    selected = Some((after, op, precedence));
                    break;
                }
            }
            let Some((after, op, p)) = selected else {
                break;
            };
            if p < min {
                break;
            }
            self.s = after;
            let apply = eval && !(op == 1 && a != 0 || op == 2 && a == 0);
            let right = self.expr(p + 1, d, apply)?;
            if eval {
                a = if apply {
                    binary(op, a, right)?
                } else {
                    u64::from(op == 1)
                };
            }
        }
        if min == 0 && self.take(b'?') {
            let yes = self.expr(0, d, eval && a != 0)?;
            if !self.take(b':') {
                return None;
            }
            let no = self.expr(0, d, eval && a == 0)?;
            a = choose(a != 0, yes, no);
        }
        Some(a)
    }
}
fn rule(m: &[u8], n: u64) -> Option<u64> {
    let Some(line) = translation(m, b"").and_then(|meta| {
        meta.split(|&b| b == b'\n' || b == 0)
            .find_map(|s| s.strip_prefix(b"Plural-Forms:"))
    }) else {
        return Some(u64::from(n != 1));
    };
    let i = line.iter().position(|&b| b == b';')?;
    let (counts, rest) = (line.get(..i)?, line.get(i + 1..)?);
    let a = counts.trim_ascii().strip_prefix(b"nplurals=")?;
    let count = Expr { s: a, n, budget: 0 }.decimal()?;
    if count == 0 {
        return Some(0);
    }
    let e = rest.trim_ascii_start().strip_prefix(b"plural=")?;
    let mut parser = Expr {
        s: e,
        n,
        budget: 512,
    };
    let which = parser.expr(0, 32, true)?;
    if !parser.take(b';') || !index_ok(which, count) {
        return None;
    }
    Some(which)
}
fn lookup(m: &[u8], key: &CStr, plural: bool, n: u64) -> Option<*mut c_char> {
    let t = translation(m, key.to_bytes())?;
    if !plural {
        return Some(t.as_ptr().cast_mut().cast());
    }
    let which = rule(m, n)?;
    let value = t
        .split_inclusive(|&b| b == 0)
        .nth(usize::try_from(which).ok()?)?;
    Some(value.as_ptr().cast_mut().cast())
}
fn translate(
    k: *const c_char,
    a: *const c_char,
    b: *const c_char,
    n: u64,
    cat: i32,
) -> *mut c_char {
    let fallback = if singular(n) { a } else { b }.cast_mut();
    if a.is_null() || !delivery_category(cat) {
        return fallback;
    }
    let locale = unsafe { __velc_locale_name(cat) };
    if locale.is_null() {
        return fallback;
    }
    let prior = unsafe { __errno_location().read() };
    let _lock = Gate::lock();
    let d = unsafe { get(if k.is_null() { __gettextdomain() } else { k }) };
    let p = binding(d);
    let got = if p.is_null() {
        None
    } else {
        let o = unsafe { &mut *p };
        catalog(o, locale, cat as usize).and_then(|m| lookup(m, unsafe { get(a) }, !b.is_null(), n))
    };
    err(prior);
    got.unwrap_or(fallback)
}
#[unsafe(no_mangle)]
extern "C" fn dcngettext(
    k: *const c_char,
    a: *const c_char,
    b: *const c_char,
    n: u64,
    cat: i32,
) -> *mut c_char {
    translate(k, a, b, n, cat)
}
#[unsafe(no_mangle)]
extern "C" fn dngettext(
    k: *const c_char,
    a: *const c_char,
    b: *const c_char,
    n: u64,
) -> *mut c_char {
    translate(k, a, b, n, 5)
}
#[unsafe(no_mangle)]
extern "C" fn dcgettext(k: *const c_char, a: *const c_char, cat: i32) -> *mut c_char {
    translate(k, a, null(), 1, cat)
}
#[unsafe(no_mangle)]
extern "C" fn dgettext(k: *const c_char, a: *const c_char) -> *mut c_char {
    translate(k, a, null(), 1, 5)
}
