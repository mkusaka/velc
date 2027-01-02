//! Locale objects with an independent selector per native thread.
#![cfg_attr(test, allow(dead_code))]
use super::locale_map::{self, C_UTF8, CATEGORIES, Map};
use super::set_errno;
use core::ffi::{CStr, c_char};
use core::ptr::{null, null_mut};
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use vstd::prelude::*;

#[cfg(kani)]
#[path = "../../../verification/bounded/locale_ext.rs"]
mod bounded;

/// The map of each category; none is the C locale.
type Maps = [Option<&'static Map>; CATEGORIES];
/// One map per category; null is the C locale. Only `set` and `new` store here,
/// and maps stay for ever. Built-in objects do not change, the others change
/// under the lock; Relaxed atomics keep a concurrent setlocale defined.
#[repr(C)]
pub struct Locale {
    maps: [AtomicPtr<Map>; CATEGORIES],
}
impl Locale {
    const fn first(map: *const Map) -> Self {
        Self {
            maps: [
                AtomicPtr::new(map.cast_mut()),
                AtomicPtr::new(null_mut()),
                AtomicPtr::new(null_mut()),
                AtomicPtr::new(null_mut()),
                AtomicPtr::new(null_mut()),
                AtomicPtr::new(null_mut()),
            ],
        }
    }
    fn new(maps: Maps) -> Self {
        Self {
            maps: maps.map(|map| AtomicPtr::new(locale_map::pointer(map).cast_mut())),
        }
    }
    #[inline(always)]
    fn map(&self, category: usize) -> Option<&'static Map> {
        locale_map::published(self.maps.get(category)?)
    }
    fn set(&self, category: usize, map: Option<&'static Map>) {
        if let Some(slot) = self.maps.get(category) {
            slot.store(locale_map::pointer(map).cast_mut(), Ordering::Relaxed);
        }
    }
    fn all(&self) -> Maps {
        core::array::from_fn(|i| self.map(i))
    }
    fn replace(&self, maps: Maps) {
        for (i, map) in maps.into_iter().enumerate() {
            self.set(i, map);
        }
    }
}
static POSIX: Locale = Locale::first(null());
static UTF8: Locale = Locale::first(&raw const C_UTF8);
static GLOBAL: Locale = Locale::first(null());
/// The environment's locale at the first use, and the C locale with its
/// character type. They let newlocale succeed without an allocation.
static DEFAULT: Locale = Locale::first(null());
static DEFAULT_CTYPE: Locale = Locale::first(null());
static DEFAULTS_READY: AtomicBool = AtomicBool::new(false);

pub(super) fn global_map(category: usize) -> Option<&'static Map> {
    GLOBAL.map(category.min(CATEGORIES - 1))
}
pub(super) fn set_global(category: usize, map: Option<&'static Map>) {
    GLOBAL.set(category.min(CATEGORIES - 1), map);
}
/// The locale that the calling thread selected, or the global one.
#[inline(always)]
fn current<'a>() -> &'a Locale {
    let p = selected().load(Ordering::Relaxed);
    // SAFETY: who selects a locale keeps it alive as long as it is selected.
    unsafe { p.as_ref() }.unwrap_or(&GLOBAL)
}
/// An address in the record of the calling thread.
#[inline(always)]
fn record(offset: usize) -> *mut u8 {
    let tp: *mut u8;
    // SAFETY: the runtime set the register before anything runs.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("mov {}, fs:[0]",out(reg)tp,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tp = crate::arch::thread_record();
        }
    }
    tp.wrapping_add(offset)
}
/// Each newly created thread starts with the process default (null).
#[inline(always)]
fn selected<'a>() -> &'a AtomicPtr<Locale> {
    // SAFETY: the word of the record that only this file uses.
    unsafe { &*record(168).cast() }
}
use velc_alloc::private::free;
fn global() -> *mut Locale {
    core::ptr::without_provenance_mut(usize::MAX)
}
fn classify(p: *mut Locale) -> u8 {
    let builtin = [&POSIX, &UTF8, &DEFAULT, &DEFAULT_CTYPE];
    handle_kind(
        p.is_null(),
        p == global(),
        builtin.iter().any(|fixed| core::ptr::eq(*fixed, p)),
    )
}
fn bad() -> *mut Locale {
    set_errno(22);
    null_mut()
}
#[inline(always)]
pub(super) fn effective_utf() -> bool {
    let [ctype, ..] = &current().maps;
    !ctype.load(Ordering::Relaxed).is_null()
}

verus! {
// 0 = missing, 1 = process-global sentinel, 2 = immutable builtin,
// 3 = caller-owned allocated object (valid-handle precondition).
#[inline(always)]
fn handle_kind(missing:bool,global:bool,builtin:bool)->(r:u8)
    ensures r==if missing {0u8}else if global{1u8}else if builtin{2u8}else{3u8},
            (r==3)==(!missing&&!global&&!builtin)
{if missing{0}else if global{1}else if builtin{2}else{3}}
#[inline(always)]
fn may_release(kind:u8)->(r:bool) ensures r==(kind==3) {kind==3}

/// Where newlocale takes a category from: 0 = the given name, 1 = the old
/// object, 2 = the environment.
#[inline(always)]
fn source(mask:i32,category:u32,has_old:bool)->(r:u8)
    requires category<6
    ensures r==if (mask as u32>>category)&1u32!=0 {0u8}else if has_old{1u8}else{2u8}
{if masked(mask,category){0}else if has_old{1}else{2}}

#[cfg(target_arch = "x86_64")]
const C_POSIX_FLAGS:[i8;14]=[127,127,127,127,127,127,127,127,127,127,127,127,127,127];
#[cfg(target_arch = "x86_64")]
proof fn posix_flag_shape()
    ensures C_POSIX_FLAGS@.len()==14, forall|i:int| 0<=i<14 ==> #[trigger] C_POSIX_FLAGS@[i]==127
{}
// Plain char is unsigned on AArch64, so CHAR_MAX is 255.
#[cfg(target_arch = "aarch64")]
const C_POSIX_FLAGS:[u8;14]=[255,255,255,255,255,255,255,255,255,255,255,255,255,255];
#[cfg(target_arch = "aarch64")]
proof fn posix_flag_shape()
    ensures C_POSIX_FLAGS@.len()==14, forall|i:int| 0<=i<14 ==> #[trigger] C_POSIX_FLAGS@[i]==255
{}
#[inline(always)]
fn masked(mask:i32,cat:u32)->(r:bool)
    requires cat<6
    ensures r==((mask as u32>>cat)&1u32!=0)
{(mask as u32>>cat)&1!=0}
#[inline(always)]
fn route(null:bool,global:bool)->(r:u8)
    ensures r==if null {0u8}else if global{1u8}else{2u8}
{if null{0}else if global{1}else{2}}
#[inline(always)]
fn key(k:i32)->(r:(i32,u32))
    ensures r.0==k>>16u32,r.1==(k as u32)&65535u32,r.1<=65535
{
    assert((k as u32)&65535u32<=65535u32) by(bit_vector);
    (k>>16,(k as u32)&65535)
}
#[inline(always)]
fn kind(item:i32,cat:i32,index:u32)->(r:u8)
    ensures r==if item==14{1u8}else if 0<=cat<=5 && index==65535{2u8}
               else if cat==1 && index<2{3u8}else if cat==2 && index<50{4u8}
               else if cat==5 && index<4{5u8}else{0u8}
{if item==14{1}else if cat>=0&&cat<=5&&index==65535{2}
 else if cat==1&&index<2{3}else if cat==2&&index<50{4}
 else if cat==5&&index<4{5}else{0}}
// Refine the family selection into an actual bounded slot in the static
// string descriptor used by the two C entrypoints.
struct InfoSlot { table:u8, at:usize }
fn info_slot(item:i32,utf:bool)->(r:InfoSlot)
    ensures {
        let cat=item>>16u32;
        // The C nl_item wire encoding uses exactly these low 16 bits.
        let index=(item as u32)&65535u32;
        (r.table==1 <==> (item==14 || 0<=cat<=5&&index==65535 || cat==1&&index<2))
        && (r.table==2 <==> cat==2&&index<50)
        && (r.table==3 <==> cat==5&&index<4)
        && (r.table==0 <==> !(item==14 || 0<=cat<=5&&index==65535 || cat==1&&index<2 || cat==2&&index<50 || cat==5&&index<4))
        && (r.table==2 || r.table==3 ==> r.at==index)
        && (r.table==1 ==> r.at==if item==14 {if utf{1usize}else{0usize}}
            else if index==65535 {if cat==0&&utf{3usize}else{2usize}}
            else if index==0 {4usize}else{5usize})
        && (r.table==1 ==> r.at<6)
        && (r.table==2 ==> r.at<50)
        && (r.table==3 ==> r.at<4)
    },
{
    let (cat,index)=key(item);
    assert(item==14 ==> cat==0&&index==14) by(bit_vector) requires cat==item>>16u32,index==(item as u32)&65535u32;
    match kind(item,cat,index) {
        1=>InfoSlot{table:1,at:if utf{1}else{0}},
        2=>InfoSlot{table:1,at:if cat==0&&utf{3}else{2}},
        3=>InfoSlot{table:1,at:if index==0{4}else{5}},
        4=>InfoSlot{table:2,at:index as usize},
        5=>InfoSlot{table:3,at:index as usize},
        _=>InfoSlot{table:0,at:0},
    }
}

}
fn same(a: &Maps, b: &Maps) -> bool {
    a.iter().zip(b).all(|(x, y)| locale_map::same(*x, *y))
}
/// # Safety
/// A nonnull name points to a C string; nonnull base is a live locale object
/// created by this libc and is not selected during mutation.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __newlocale(
    mask: i32,
    name: *const c_char,
    old: *mut Locale,
) -> *mut Locale {
    let kind = classify(old);
    if kind == 1 || (name.is_null() && mask & 63 != 0) {
        return bad();
    }
    let name = if name.is_null() {
        &[]
    } else {
        // SAFETY: the contract.
        unsafe { CStr::from_ptr(name) }.to_bytes()
    };
    // SAFETY: the contract.
    let base = unsafe { old.as_ref() };
    let lock = locale_map::lock();
    let maps: Maps = core::array::from_fn(|i| match (source(mask, i as u32, kind != 0), base) {
        (0, _) => locale_map::find(i, name, &lock),
        (1, Some(base)) => base.map(i),
        _ => locale_map::find(i, b"", &lock),
    });
    if may_release(kind)
        && let Some(base) = base
    {
        base.replace(maps);
        return old;
    }
    if let Some(fixed) = [&POSIX, &UTF8]
        .into_iter()
        .find(|fixed| same(&maps, &fixed.all()))
    {
        return (&raw const *fixed).cast_mut();
    }
    if !DEFAULTS_READY.load(Ordering::Relaxed) {
        let all: Maps = core::array::from_fn(|i| locale_map::find(i, b"", &lock));
        DEFAULT.replace(all);
        let [first, ..] = all;
        DEFAULT_CTYPE.set(0, first);
        DEFAULTS_READY.store(true, Ordering::Relaxed);
    }
    if let Some(fixed) = [&DEFAULT, &DEFAULT_CTYPE]
        .into_iter()
        .find(|fixed| same(&maps, &fixed.all()))
    {
        return (&raw const *fixed).cast_mut();
    }
    locale_map::keep(Locale::new(maps))
}
/// # Safety
/// Input is a live owned locale object or LC_GLOBAL_LOCALE.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __duplocale(p: *mut Locale) -> *mut Locale {
    let from = match route(p.is_null(), p == global()) {
        0 => return bad(),
        1 => &GLOBAL,
        // SAFETY: the contract.
        _ => unsafe { &*p },
    };
    locale_map::keep(Locale::new(from.all()))
}
/// # Safety
/// Non-null input is a live locale object not currently selected.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn freelocale(p: *mut Locale) {
    if may_release(classify(p)) {
        // SAFETY: the contract; the object came from `keep`.
        unsafe { free(p.cast()) }
    }
}
/// # Safety
/// Non-null input is live for the entire selection period, or LC_GLOBAL_LOCALE.
/// The borrowed handle is private to the calling thread.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __uselocale(p: *mut Locale) -> *mut Locale {
    let old = match route(p.is_null(), p == global()) {
        0 => selected().load(Ordering::Relaxed),
        1 => selected().swap(null_mut(), Ordering::Relaxed),
        _ => selected().swap(p, Ordering::Relaxed),
    };
    if old.is_null() { global() } else { old }
}

verus! {
// Ten thin pointers, fourteen native chars and C tail padding.
#[repr(C)]
struct LConv {
    decimal_point: &'static [u8; 2],
    empty: [&'static [u8; 1]; 9],
    flags: [c_char; 14],
}

spec fn posix_lconv(c: &LConv) -> bool {
    &&& c.decimal_point@[0] == b'.' && c.decimal_point@[1] == 0
    &&& forall |i: int| 0 <= i < 9 ==> #[trigger] c.empty@[i]@[0] == 0
    &&& c.flags@ == C_POSIX_FLAGS@
}

exec static CCONV: LConv
    ensures posix_lconv(&CCONV),
{
    LConv { decimal_point: &[b'.', 0], empty: [&[0]; 9], flags: C_POSIX_FLAGS }
}

/// The C caller may inspect but not modify the returned record or strings.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn localeconv() -> (r: &'static LConv)
    ensures posix_lconv(r),
{
    &CCONV
}
}
const _: () = assert!(core::mem::size_of::<LConv>() == 96);
const _: () = assert!(core::mem::offset_of!(LConv, flags) == 80);
const _: () = assert!(core::mem::size_of::<&LConv>() == core::mem::size_of::<*const LConv>());
const EMPTY: &CStr = c"";

const TIME: [&CStr; 50] = [
    c"Sun",
    c"Mon",
    c"Tue",
    c"Wed",
    c"Thu",
    c"Fri",
    c"Sat",
    c"Sunday",
    c"Monday",
    c"Tuesday",
    c"Wednesday",
    c"Thursday",
    c"Friday",
    c"Saturday",
    c"Jan",
    c"Feb",
    c"Mar",
    c"Apr",
    c"May",
    c"Jun",
    c"Jul",
    c"Aug",
    c"Sep",
    c"Oct",
    c"Nov",
    c"Dec",
    c"January",
    c"February",
    c"March",
    c"April",
    c"May",
    c"June",
    c"July",
    c"August",
    c"September",
    c"October",
    c"November",
    c"December",
    c"AM",
    c"PM",
    c"%a %b %e %T %Y",
    c"%m/%d/%y",
    c"%H:%M:%S",
    c"%I:%M:%S %p",
    c"",
    c"",
    c"%m/%d/%y",
    c"0123456789",
    c"%a %b %e %T %Y",
    c"%H:%M:%S",
];
const ANSWER: [&CStr; 4] = [c"^[yY]", c"^[nN]", c"yes", c"no"];
const COMMON: [&CStr; 6] = [c"ASCII", c"UTF-8", c"C", c"C.UTF-8", c".", EMPTY];
fn lookup(item: i32, loc: &Locale) -> *mut c_char {
    let slot = info_slot(item, loc.map(0).is_some());
    let category = (item >> 16) as usize;
    let s = match slot.table {
        // The verified plan bounds the category of a locale name request.
        1 if slot.at == 2 || slot.at == 3 => {
            return locale_map::label(loc.map(category)).cast_mut();
        }
        1 => COMMON.get(slot.at).copied(),
        2 => TIME.get(slot.at).copied(),
        3 => ANSWER.get(slot.at).copied(),
        _ => None,
    };
    let s = s.unwrap_or(EMPTY);
    match loc.map(category) {
        Some(map) if slot.table >= 2 && !s.is_empty() => locale_map::translate(s, map),
        _ => s.as_ptr(),
    }
    .cast_mut()
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __nl_langinfo(item: i32) -> *mut c_char {
    lookup(item, current())
}
/// # Safety
/// Locale is a live explicit locale object; null/global sentinels are not valid POSIX inputs.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __nl_langinfo_l(item: i32, loc: *mut Locale) -> *mut c_char {
    if loc.is_null() || loc == global() {
        return EMPTY.as_ptr().cast_mut();
    }
    // SAFETY: the contract.
    lookup(item, unsafe { &*loc })
}

/// Translate library text for one category; null is the calling thread's
/// locale. See velc_base::translate for the weak definition other components carry.
///
/// # Safety
/// The message is a C string and the locale is null or a live object.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub(super) unsafe extern "C" fn __velc_lctrans(
    message: *const c_char,
    category: i32,
    loc: *const Locale,
) -> *const c_char {
    let loc = if loc.is_null() || core::ptr::eq(loc, global()) {
        current()
    } else {
        // SAFETY: the contract.
        unsafe { &*loc }
    };
    match usize::try_from(category).ok().and_then(|i| loc.map(i)) {
        // SAFETY: the contract.
        Some(map) => locale_map::translate(unsafe { CStr::from_ptr(message) }, map),
        None => message,
    }
}
/// The name of one category of the calling thread's locale, or null when it
/// is the C locale. The pointer identifies the locale for the whole process.
#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_locale_name(category: i32) -> *const c_char {
    usize::try_from(category)
        .ok()
        .and_then(|i| current().map(i))
        .map_or(null(), Map::name)
}
#[cfg(not(test))]
core::arch::global_asm!(".hidden __velc_lctrans, __velc_locale_name");
#[cfg(not(test))]
core::arch::global_asm!(
    ".weak newlocale",
    ".set newlocale,__newlocale",
    ".weak duplocale",
    ".set duplocale,__duplocale",
    ".weak __freelocale",
    ".set __freelocale,freelocale",
    ".weak uselocale",
    ".set uselocale,__uselocale",
    ".weak nl_langinfo",
    ".set nl_langinfo,__nl_langinfo",
    ".weak nl_langinfo_l",
    ".set nl_langinfo_l,__nl_langinfo_l",
);
