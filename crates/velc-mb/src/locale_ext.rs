//! Built-in locale objects with an independent selector per native thread.
#![cfg_attr(test, allow(dead_code))]
use core::ffi::{CStr, c_char, c_void};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicPtr, Ordering};
use vstd::prelude::*;

#[repr(C)]
pub struct Locale {
    utf: bool,
}
static POSIX: Locale = Locale { utf: false };
static UTF8: Locale = Locale { utf: true };
// The caller guarantees lifetime of a non-global selected locale.
// Each newly created thread starts with the process default (null).
fn selection(next: Option<*mut Locale>) -> *mut Locale {
    let tp: *mut u8;
    unsafe {
        #[cfg(target_arch = "x86_64")] core::arch::asm!("mov {}, fs:[0]",out(reg)tp,options(nostack,readonly,preserves_flags)); #[cfg(target_arch = "aarch64")] { tp = crate::arch::thread_record(); }
        let slot = &*tp.add(168).cast::<AtomicPtr<Locale>>();
        match next {
            None => slot.load(Ordering::Relaxed),
            Some(p) => slot.swap(p, Ordering::Relaxed),
        }
    }
}
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}
fn global() -> *mut Locale {
    core::ptr::without_provenance_mut(usize::MAX)
}
fn base(utf: bool) -> *mut Locale {
    if utf {
        (&raw const UTF8).cast_mut()
    } else {
        (&raw const POSIX).cast_mut()
    }
}
fn classify(p: *mut Locale) -> u8 {
    handle_kind(
        p.is_null(),
        p == global(),
        p == base(false) || p == base(true),
    )
}
fn bad() -> *mut Locale {
    unsafe {
        super::__errno_location().write(22);
    }
    null_mut()
}
#[inline(always)]
pub(super) fn effective_utf() -> bool {
    let p = selection(None);
    if p.is_null() {
        super::UTF.load(Ordering::Relaxed)
    } else {
        unsafe { (*p).utf }
    }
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

struct Publication{utf:bool,reuse:bool}
#[inline(always)]
fn publication(valid:bool,kind:u8,mask:i32,old:bool,selection:bool,env:bool)->(r:Option<Publication>)
    ensures r.is_none()==(!valid||kind==1),
        match r { None=>true, Some(p)=>p.reuse==(kind==3) &&
                p.utf==if (mask as u32>>0u32)&1u32!=0 {selection}else if kind!=0{old}else{env} }
{
    if !valid||kind==1{return None;}
    Some(Publication{utf:choose_utf(masked(mask,0),kind!=0,old,selection,env),reuse:kind==3})
}
#[inline(always)]
fn duplicate_mode(kind:u8,global_mode:bool,explicit:bool)->(r:Option<bool>)
    ensures r==if kind==0{None}else if kind==1{Some(global_mode)}else{Some(explicit)}
{if kind==0{None}else if kind==1{Some(global_mode)}else{Some(explicit)}}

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
fn choose_utf(masked:bool,has_base:bool,base:bool,selected:bool,env:bool)->(r:bool)
    ensures r==if masked {selected}else if has_base{base}else{env}
{if masked {selected}else if has_base{base}else{env}}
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
unsafe fn fresh(utf: bool) -> *mut Locale {
    let q = unsafe { malloc(core::mem::size_of::<Locale>()) }.cast::<Locale>();
    if !q.is_null() {
        unsafe {
            q.write(Locale { utf });
        }
    }
    q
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
    let mut valid = mask >= 0 && !name.is_null() && kind != 1;
    let mut selection = false;
    let mut env = false;
    let label = if valid {
        unsafe { CStr::from_ptr(name) }.to_bytes()
    } else {
        &[]
    };
    for cat in 0..6u32 {
        if !valid {
            break;
        }
        if masked(mask, cat) {
            let v = if label.is_empty() {
                super::env_kind(cat as usize)
            } else {
                super::builtin(label)
            };
            let Some(v) = v else {
                valid = false;
                break;
            };
            if cat == 0 {
                selection = v;
            }
        } else if old.is_null() {
            let Some(v) = super::env_kind(cat as usize) else {
                valid = false;
                break;
            };
            if cat == 0 {
                env = v;
            }
        }
    }
    // Planning and validation do not mutate the old object, selection
    // slot or process-global mode. Only a valid owned plan is written.
    let old_value = valid && kind >= 2 && unsafe { (*old).utf };
    let Some(plan) = publication(valid, kind, mask, old_value, selection, env) else {
        return bad();
    };
    if plan.reuse {
        unsafe {
            old.write(Locale { utf: plan.utf });
        }
        old
    } else {
        base(plan.utf)
    }
}
/// # Safety
/// Input is a live owned locale object or LC_GLOBAL_LOCALE.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __duplocale(p: *mut Locale) -> *mut Locale {
    let kind = classify(p);
    let local = kind >= 2 && unsafe { (*p).utf };
    let Some(utf) = duplicate_mode(kind, super::UTF.load(Ordering::Relaxed), local) else {
        return bad();
    };
    unsafe { fresh(utf) }
}
/// # Safety
/// Non-null input is a live locale object not currently selected.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn freelocale(p: *mut Locale) {
    if may_release(classify(p)) {
        unsafe {
            free(p.cast());
        }
    }
}
/// # Safety
/// Non-null input is live for the entire selection period, or LC_GLOBAL_LOCALE.
/// The borrowed handle is private to the calling thread.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __uselocale(p: *mut Locale) -> *mut Locale {
    let old = match route(p.is_null(), p == global()) {
        0 => selection(None),
        1 => selection(Some(null_mut())),
        _ => selection(Some(p)),
    };
    if old.is_null() { global() } else { old }
}

// This is the exact x86_64 C lconv representation: ten pointer fields
// followed by fourteen scalar chars and C layout tail padding.
#[repr(C)]
pub struct LConv {
    p: [*const c_char; 10],
    flags: [c_char; 14],
}
const _: () = assert!(core::mem::size_of::<LConv>() == 96);
const _: () = assert!(core::mem::offset_of!(LConv, flags) == 80);
// Immutable descriptor and read-only static, terminated field strings.
unsafe impl Sync for LConv {}
const EMPTY: &CStr = c"";
static CCONV: LConv = LConv {
    p: [
        c".".as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
        EMPTY.as_ptr(),
    ],
    flags: C_POSIX_FLAGS,
};
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn localeconv() -> *mut LConv {
    (&raw const CCONV).cast_mut()
}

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
fn lookup(item: i32, utf: bool) -> *mut c_char {
    let slot = info_slot(item, utf);
    let s = match slot.table {
        1 => COMMON.get(slot.at).copied(),
        2 => TIME.get(slot.at).copied(),
        3 => ANSWER.get(slot.at).copied(),
        _ => None,
    };
    s.unwrap_or(EMPTY).as_ptr().cast_mut()
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __nl_langinfo(item: i32) -> *mut c_char {
    lookup(item, effective_utf())
}
/// # Safety
/// Locale is a live explicit locale object; null/global sentinels are not valid POSIX inputs.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __nl_langinfo_l(item: i32, loc: *mut Locale) -> *mut c_char {
    if loc.is_null() || loc == global() {
        return EMPTY.as_ptr().cast_mut();
    }
    lookup(item, unsafe { (*loc).utf })
}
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
