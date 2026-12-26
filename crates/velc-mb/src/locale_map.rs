//! Named locale categories, following musl 1.2.6.
//!
//! A category is either the C locale (null) or a map. Any acceptable name
//! yields a map, because applications select their own message catalogues by
//! that name even when no locale file exists. A file found through
//! MUSL_LOCPATH supplies translations of the library's own messages. Maps are
//! interned by name and never released, so pointers to them stay valid.
use super::__errno_location;
use core::ffi::{CStr, c_char, c_void};
use core::ptr::null;
use vstd::prelude::*;

pub(super) const CATEGORIES: usize = 6;
const NAME_ROOM: usize = 24;
const PATH_ROOM: usize = 256;
/// Six names of at most 23 bytes, each followed by a separator.
pub(super) const JOINED: usize = CATEGORIES * NAME_ROOM;

#[repr(C)]
pub(super) struct Map {
    data: *const c_void,
    size: usize,
    name: [u8; NAME_ROOM],
    next: *const Map,
}
// Maps are immutable once published, and publication happens under the lock.
unsafe impl Sync for Map {}
impl Map {
    pub(super) fn name(&self) -> *const c_char {
        self.name.as_ptr().cast()
    }
}
pub(super) static C_UTF8: Map = Map {
    data: null(),
    size: 0,
    name: *b"C.UTF-8\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
    next: null(),
};
static mut NAMED: *const Map = null();

unsafe extern "C" {
    fn getenv(name: *const c_char) -> *mut c_char;
    // Its own memory, as in musl: a malloc of the program may call this unit.
    #[link_name = "__velc_malloc"]
    fn malloc(n: usize) -> *mut c_void;
    fn __getauxval(kind: u64) -> u64;
    fn __mo_lookup(data: *const c_void, size: usize, key: *const c_char) -> *const c_char;
}
core::arch::global_asm!(".hidden __velc_malloc");

static LOCK: Lock = Lock::new();
/// Serialises changes of the global locale and of the list of maps.
pub(super) struct Guard(&'static Lock);
impl Guard {
    pub(super) fn take() -> Self {
        LOCK.acquire();
        Self(&LOCK)
    }
}
impl Drop for Guard {
    #[inline(always)]
    fn drop(&mut self) {
        self.0.release();
    }
}
/// Close the lock for fork (-1), then open it in the parent (0) or child (1).
#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_locale_fork_gate(phase: i32) {
    let guard = if phase < 0 {
        Guard::take()
    } else {
        Guard(&LOCK)
    };
    if phase < 0 {
        core::mem::forget(guard);
    }
}
#[cfg(not(test))]
core::arch::global_asm!(".hidden __velc_locale_fork_gate");

verus! {
/// Names have at most 23 bytes, no leading dot and no slash.
spec fn acceptable(s:Seq<u8>)->bool {
    s.len()<=23 && (s.len()>0 ==> s[0]!=46) && forall|i:int| 0<=i<s.len() ==> #[trigger] s[i]!=47
}
fn name_ok(s:&[u8])->(r:bool)
    ensures r==acceptable(s@)
{
    if s.len()>23 || (!s.is_empty() && s[0]==46) {return false;}
    let mut i=0usize;
    while i<s.len()
        invariant i<=s.len(), forall|k:int| 0<=k<i ==> #[trigger] s@[k]!=47
        decreases s.len()-i
    {
        if s[i]==47 {return false;}
        i+=1;
    }
    true
}
/// 1 = C or POSIX, 2 = C.UTF-8, 0 = any other name.
#[allow(clippy::if_same_then_else)]
fn builtin(s:&[u8])->(r:u8)
    ensures
        r==1 <==> (s@=~=seq![67u8] || s@=~=seq![80u8,79,83,73,88]),
        r==2 <==> s@=~=seq![67u8,46,85,84,70,45,56],
        r<=2
{
    if s.len()==1 && s[0]==67 {1}
    else if s.len()==5 && s[0]==80 && s[1]==79 && s[2]==83 && s[3]==73 && s[4]==88 {1}
    else if s.len()==7 && s[0]==67 && s[1]==46 && s[2]==85 && s[3]==84 && s[4]==70
        && s[5]==45 && s[6]==56 {2}
    else {0}
}
/// Length of the part before the first separator.
pub(super) fn part_length(s:&[u8], separator:u8)->(r:usize)
    ensures r<=s.len(), r<s.len() ==> s@[r as int]==separator,
        forall|k:int| 0<=k<r ==> #[trigger] s@[k]!=separator
{
    let mut i=0usize;
    while i<s.len()
        invariant i<=s.len(), forall|k:int| 0<=k<i ==> #[trigger] s@[k]!=separator
        decreases s.len()-i
    {
        if s[i]==separator {return i;}
        i+=1;
    }
    i
}
/// Whether directory, slash, name and terminator fit, with musl's margin.
fn path_fits(directory:usize, name:usize)->(r:bool)
    requires name<=23
    ensures r==(directory as int+name as int+2 < 256)
{ directory<256-name-2 }
/// The next write position of the joined name of all categories.
pub(super) fn joined_next(i:usize, at:usize, len:usize)->(r:usize)
    requires i<6, at<=24*i, len<=23
    ensures r==at+len+1, r<=24*(i+1), r<=144
{ let _=i; at+len+1 }
}

/// Copy at most 23 name bytes into a zeroed, hence terminated, field.
pub(super) fn field(name: &[u8]) -> [u8; NAME_ROOM] {
    let mut out = [0; NAME_ROOM];
    for (to, from) in out.iter_mut().take(NAME_ROOM - 1).zip(name) {
        *to = *from;
    }
    out
}

fn raw(op: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> isize {
    let r: usize;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("syscall", inlateout("rax") op => r, in("rdi") a, in("rsi") b,
            in("rdx") c, in("r10") d, in("r8") e, in("r9") f,
            lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(op, a, b, c, d, e, f);
        }
    }
    r.cast_signed()
}
fn failed(r: isize) -> bool {
    if (-4095..0).contains(&r) {
        unsafe { __errno_location().write(-r as i32) };
        return true;
    }
    false
}
/// Map a whole file read-only. The mapping is never removed.
fn map_file(path: &[u8; PATH_ROOM]) -> Option<(*const c_void, usize)> {
    // openat(AT_FDCWD, path, O_CLOEXEC | O_NONBLOCK)
    let fd = raw(
        257,
        -100isize as usize,
        path.as_ptr().expose_provenance(),
        0x80800,
        0,
        0,
        0,
    );
    if failed(fd) {
        return None;
    }
    // struct stat is 144 bytes on x86_64 and 128 on AArch64; st_size is the
    // seventh word on both.
    let mut stat = [0u64; 18];
    let mut mapped = None;
    if !failed(raw(
        5,
        fd as usize,
        stat.as_mut_ptr().expose_provenance(),
        0,
        0,
        0,
        0,
    )) {
        let [_, _, _, _, _, _, size, ..] = stat;
        let size = size as usize;
        // mmap(NULL, size, PROT_READ, MAP_SHARED, fd, 0)
        let at = raw(9, 0, size, 1, 1, fd as usize, 0);
        if !failed(at) {
            mapped = Some((core::ptr::with_exposed_provenance(at as usize), size));
        }
    }
    raw(3, fd as usize, 0, 0, 0, 0, 0);
    mapped
}

const VARIABLES: [&CStr; CATEGORIES] = [
    c"LC_CTYPE",
    c"LC_NUMERIC",
    c"LC_TIME",
    c"LC_COLLATE",
    c"LC_MONETARY",
    c"LC_MESSAGES",
];
fn variable(name: &CStr) -> Option<&'static [u8]> {
    // The environment string is read before the caller regains control.
    let p = unsafe { getenv(name.as_ptr()) };
    if p.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(p) }.to_bytes();
    (!s.is_empty()).then_some(s)
}
fn secure() -> bool {
    // Every Linux process has AT_SECURE; a missing entry is treated as set.
    let errno = unsafe { __errno_location() };
    let before = unsafe { errno.read() };
    unsafe { errno.write(0) };
    let flag = unsafe { __getauxval(23) };
    let missing = unsafe { errno.read() } != 0;
    unsafe { errno.write(before) };
    flag != 0 || missing
}
fn locale_file(name: &[u8]) -> Option<(*const c_void, usize)> {
    let mut rest = if secure() {
        return None;
    } else {
        variable(c"MUSL_LOCPATH")?
    };
    while !rest.is_empty() {
        let (directory, tail) = rest.split_at_checked(part_length(rest, b':'))?;
        rest = tail.get(1..).unwrap_or_default();
        if !path_fits(directory.len(), name.len()) {
            continue;
        }
        let mut path = [0; PATH_ROOM];
        let bytes = directory.iter().chain(b"/").chain(name);
        for (to, from) in path.iter_mut().zip(bytes) {
            *to = *from;
        }
        let found = map_file(&path);
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The map for `name` in `category`; an empty name reads the environment.
pub(super) fn find(category: usize, name: &[u8], _locked: &Guard) -> *const Map {
    let utf8: &[u8] = b"C.UTF-8";
    let mut name = name;
    if name.is_empty() {
        let own = VARIABLES.get(category).copied().unwrap_or(c"LC_CTYPE");
        name = variable(c"LC_ALL")
            .or_else(|| variable(own))
            .or_else(|| variable(c"LANG"))
            .unwrap_or(utf8);
    }
    if !name_ok(name) {
        name = utf8;
    }
    match builtin(name) {
        0 => {}
        2 if category == 0 => return &raw const C_UTF8,
        _ => return null(),
    }
    let label = field(name);
    // SAFETY: the list is only extended under the lock, by immutable maps.
    unsafe {
        let mut p = NAMED;
        while !p.is_null() {
            if (*p).name == label {
                return p;
            }
            p = (*p).next;
        }
        // Without a file the map only records the name.
        let (data, size) = locale_file(name).unwrap_or((null(), 0));
        let new = malloc(size_of::<Map>()).cast::<Map>();
        if new.is_null() {
            if !data.is_null() {
                raw(11, data.expose_provenance(), size, 0, 0, 0, 0);
            }
            // Only the C locale has a null character type category.
            return if category == 0 {
                &raw const C_UTF8
            } else {
                null()
            };
        }
        new.write(Map {
            data,
            size,
            name: label,
            next: NAMED,
        });
        NAMED = new;
        new
    }
}

/// The translation of `message` in a map, or the message itself.
///
/// # Safety
/// The map is null or published; the message is a C string.
pub(super) unsafe fn translate(message: *const c_char, map: *const Map) -> *const c_char {
    let Some(map) = (unsafe { map.as_ref() }) else {
        return message;
    };
    if map.data.is_null() {
        return message;
    }
    let found = unsafe { __mo_lookup(map.data, map.size, message) };
    if found.is_null() { message } else { found }
}

/// Text of a map's name; the C locale has no map.
pub(super) fn label(map: *const Map) -> *const c_char {
    // SAFETY: maps are never released.
    unsafe { map.as_ref() }.map_or(c"C".as_ptr(), Map::name)
}

#[path = "../../velc-lock/src/lib.rs"]
mod sleeping;
use sleeping::Lock;
