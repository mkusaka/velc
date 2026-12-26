#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::{CStr, c_char, c_void},
    ptr, slice,
};
use vstd::prelude::*;

mod nscd;
mod utmp;

type Ch = *mut c_char;
#[repr(C)]
pub struct Pw {
    name: Ch,
    password: Ch,
    uid: u32,
    gid: u32,
    gecos: Ch,
    dir: Ch,
    shell: Ch,
}
#[repr(C)]
pub struct Gr {
    name: Ch,
    password: Ch,
    gid: u32,
    members: *mut Ch,
}
const _: () = assert!(core::mem::size_of::<Pw>() == 48 && core::mem::size_of::<Gr>() == 32);
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn getenv(name: *const c_char) -> Ch;
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut c_void;
    fn fmemopen(bytes: *mut c_void, size: usize, mode: *const c_char) -> *mut c_void;
    fn fclose(file: *mut c_void) -> i32;
    fn getline(line: *mut Ch, size: *mut usize, file: *mut c_void) -> isize;
    fn ferror(file: *mut c_void) -> i32;
    fn free(p: *mut c_void);
    fn malloc(n: usize) -> *mut c_void;
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
}
/// No cancellation is acted upon while this lives, because the functions
/// below own streams and allocations.
struct Uncancelled(i32);
impl Uncancelled {
    fn new() -> Self {
        let mut old = 0;
        // SAFETY: a valid state and a live output.
        unsafe { pthread_setcancelstate(1, &raw mut old) };
        Self(old)
    }
}
impl Drop for Uncancelled {
    #[inline(always)]
    fn drop(&mut self) {
        // SAFETY: the state that was read above.
        unsafe { pthread_setcancelstate(self.0, ptr::null_mut()) };
    }
}
verus! {
#[allow(clippy::manual_range_contains)]
fn digit(b:u8)->(r:Option<u32>)
 ensures r.is_some()==(48<=b<=57), r.is_some() ==> r.unwrap() as int==b as int-48
{if b<48 || b>57 {None}else{Some((b-48) as u32)}}

fn accum(n:u32,d:u32)->(r:u32)
 requires d<=9
 ensures r as int==(10*n as int+d as int)%4294967296
{let wide=n as u64*10+d as u64; (wide%4294967296) as u32}

fn membership_count(n:i32,max:i32)->(r:(Option<i32>,bool))
 requires n>=1
 ensures r.0.is_none()==(n==i32::MAX),
 r.0.is_some() ==> r.0.unwrap() as int==n as int+1 && r.1==(r.0.unwrap()<=max)
{if n==i32::MAX {(None,false)}else{let next=n+1;(Some(next),next<=max)}}

fn group_room(cap:usize,count:usize,size:usize,offset:usize)->(r:Option<(usize,usize)>)
 requires offset<16
 ensures r.is_some()==(cap as int+(count as int+1)*8+32 <= size as int),
 r.is_some() ==> (r.unwrap().0 as int==(16-offset as int)%16
 && r.unwrap().1 as int==(count as int+1)*8
 && r.unwrap().0 as int+r.unwrap().1 as int+cap as int<=size as int)
{
 if size<32 || cap>size-32 {return None;}
 let available=size-32-cap;
 if count>=available/8 {return None;}
 Some(((16-offset)%16,(count+1)*8))
}
fn copy_room(used:usize,required:usize,size:usize)->(b:bool)
 ensures b==(used<=required<=size)
{used<=required && required<=size}

fn colon_at(byte:u8,index:usize)->(r:bool)
 ensures r==(byte==58 && index!=0)
{byte==58 && index!=0}
#[allow(clippy::question_mark,clippy::collapsible_if)]
fn next_colon(s:&[u8],start:usize)->(r:Option<usize>)
 ensures r.is_some() ==> start<=r.unwrap()<s.len() && s[r.unwrap() as int]==58,
  r.is_some() ==> forall|i:int| start<=i<r.unwrap() && i!=0 ==> #[trigger] s[i]!=58,
  r.is_none() ==> forall|i:int| start<=i<s.len() && i!=0 ==> #[trigger] s[i]!=58
{
 if start>=s.len(){return None;}
 let mut i=start;
 while i<s.len()
 invariant start<=i<=s.len(), forall|j:int| start<=j<i && j!=0 ==> #[trigger] s[j]!=58
 decreases s.len()-i
 {
  if let Some(c)=s.get(i).copied(){
   if colon_at(c,i){return Some(i);}
  }
  i+=1;
 }
 None
}
fn after_colon(i:usize,_n:usize)->(r:Option<usize>)
 ensures r==if i<_n{Some((i+1) as usize)}else{None}
{if i<_n{Some(i+1)}else{None}}
/// The bytes of a name in front of a zero. Only the first byte can be one.
fn name_extent(first:u8,end:usize)->(r:usize)
 ensures r==if first==0{0usize}else{end}
{if first==0{0}else{end}}
fn comma_at(byte:u8,skip:bool)->(r:(bool,bool))
 ensures r.0==(!skip && byte==44),r.1==r.0
{(!skip && byte==44,!skip && byte==44)}
fn record_match(by_name:bool,equal_name:bool,want:u32,got:u32)->(ok:bool)
 ensures ok==if by_name {equal_name}else{want==got}
{if by_name {equal_name}else{want==got}}
fn login_fits(n:usize,cap:usize)->(r:bool)
 ensures r==(n<cap)
{n<cap}

fn shell_transition(open:bool,live:bool)->(needed:bool)
    ensures needed == (open != live),
{open != live}

fn shell_line_extent(got:isize,capacity:usize)->(last:Option<usize>)
    ensures last.is_some() <==> (0<got<capacity),
        last.is_some() ==> last.unwrap() as int+1==got && last.unwrap()<capacity,
{
    if got<=0 || got as usize>=capacity {None}else{Some(got as usize-1)}
}

fn shell_line_route(first:u8,last:u8)->(r:(bool,bool))
    ensures r.0==(first!=b'#' && first!=b'\n'),
            r.1==(r.0 && last==b'\n'),
{
    let keep=first!=b'#' && first!=b'\n';
    (keep,keep && last==b'\n')
}

fn err(raw:usize)->(e:i32)
 ensures if raw>=usize::MAX-4094 {1<=e<=4095 && raw as int+e as int==usize::MAX as int+1}else{e==0}
{if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32}else{0}}
}
fn errno() -> i32 {
    unsafe { __errno_location().read() }
}
fn set_errno(e: i32) {
    unsafe { __errno_location().write(e) }
}
#[unsafe(no_mangle)]
/// # Safety
/// When n is positive, destination can hold n native gid_t elements.
pub unsafe extern "C" fn getgroups(n: i32, out: *mut u32) -> i32 {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")115usize=>r,in("rdi")n as usize,in("rsi")out,
 lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(115usize),
                crate::arch::Word::word(n as usize),
                crate::arch::Word::word(out),
                0,
                0,
                0,
                0,
            ) as _;
        }
    }
    let e = err(r);
    if e != 0 {
        set_errno(e);
        -1
    } else {
        r as i32
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Output denotes cap writable bytes; environment is stable during the call.
pub unsafe extern "C" fn getlogin_r(out: Ch, cap: usize) -> i32 {
    let p = unsafe { getenv(c"LOGNAME".as_ptr()) };
    if p.is_null() {
        return 6;
    }
    let s = unsafe { CStr::from_ptr(p) };
    if !login_fits(s.count_bytes(), cap) {
        return 34;
    }
    let n = s.to_bytes_with_nul().len();
    unsafe { ptr::copy_nonoverlapping(p, out, n) };
    0
}
struct File {
    file: *mut c_void,
    line: Ch,
    capacity: usize,
    owns: bool,
    /// Members of the last group that was read.
    members: usize,
}
impl File {
    fn open(path: &CStr) -> Result<Self, i32> {
        let f = unsafe { fopen(path.as_ptr(), c"rbe".as_ptr()) };
        if f.is_null() {
            Err(errno())
        } else {
            Ok(Self {
                file: f,
                line: ptr::null_mut(),
                capacity: 0,
                owns: true,
                members: 0,
            })
        }
    }
    fn borrowed(file: *mut c_void) -> Self {
        Self {
            file,
            line: ptr::null_mut(),
            capacity: 0,
            owns: false,
            members: 0,
        }
    }
    fn line(&mut self) -> Result<Option<&mut [u8]>, i32> {
        let n = unsafe { getline(&raw mut self.line, &raw mut self.capacity, self.file) };
        if n <= 0 {
            return if unsafe { ferror(self.file) } != 0 {
                Err(errno())
            } else {
                Ok(None)
            };
        }
        let s = unsafe { slice::from_raw_parts_mut(self.line.cast::<u8>(), n as usize + 1) };
        // Pinned musl clears the last read byte, whether newline or not.
        if let Some(b) = s.get_mut(n as usize - 1) {
            *b = 0;
        }
        // The first byte is part of the name, whatever it is.
        let len = s.iter().skip(1).position(|&b| b == 0).map_or(1, |i| i + 1);
        Ok(s.get_mut(..len))
    }
    fn own_line(&mut self) -> Ch {
        core::mem::replace(&mut self.line, ptr::null_mut())
    }
}
impl Drop for File {
    #[inline(always)]
    fn drop(&mut self) {
        unsafe {
            free(self.line.cast());
            if self.owns {
                fclose(self.file);
            }
        }
    }
}

fn number(s: &[u8]) -> Option<u32> {
    let mut n = 0;
    for &b in s {
        n = accum(n, digit(b)?);
    }
    Some(n)
}
/// The colons of a line. The first byte is none.
fn fields_at<const N: usize>(s: &[u8]) -> Option<[usize; N]> {
    let mut cuts = [0; N];
    let mut next = 1;
    for at in &mut cuts {
        *at = next_colon(s, next)?;
        next = after_colon(*at, s.len())?;
    }
    Some(cuts)
}
enum Query<'a> {
    Name(&'a [u8]),
    Id(u32),
    Any,
}
impl Query<'_> {
    fn matches(&self, name: &[u8], id: u32) -> bool {
        match self {
            Self::Name(n) => record_match(true, *n == name, 0, id),
            Self::Id(i) => record_match(false, false, *i, id),
            Self::Any => true,
        }
    }
}
/// The name of a line whose first colon is at `end`.
fn name_of(line: &[u8], end: usize) -> &[u8] {
    let first = line.first().copied().unwrap_or(0);
    line.get(..name_extent(first, end)).unwrap_or(&[])
}
static mut PW: Pw = Pw {
    name: ptr::null_mut(),
    password: ptr::null_mut(),
    uid: 0,
    gid: 0,
    gecos: ptr::null_mut(),
    dir: ptr::null_mut(),
    shell: ptr::null_mut(),
};
static mut GR: Gr = Gr {
    name: ptr::null_mut(),
    password: ptr::null_mut(),
    gid: 0,
    members: ptr::null_mut(),
};

fn lookup_pw(q: Query<'_>) -> Result<Option<(Pw, usize, usize)>, i32> {
    let _guard = Uncancelled::new();
    // The file is closed before the daemon is asked.
    let found = next_pw(&mut File::open(c"/etc/passwd")?, &q);
    match found {
        Ok(None) | Err(2 | 20) => nscd::passwd(&q),
        found => found,
    }
}
fn next_pw(f: &mut File, q: &Query<'_>) -> Result<Option<(Pw, usize, usize)>, i32> {
    while let Some(s) = f.line()? {
        let Some([a, b, c, d, e, g]) = fields_at::<6>(s) else {
            continue;
        };
        let (Some(uid), Some(gid)) = (
            s.get(b + 1..c).and_then(number),
            s.get(c + 1..d).and_then(number),
        ) else {
            continue;
        };
        if !q.matches(name_of(s, a), uid) {
            continue;
        }
        for i in [a, b, c, d, e, g] {
            if let Some(b) = s.get_mut(i) {
                *b = 0;
            }
        }
        let used = s.len() + 1;
        let capacity = f.capacity;
        let p = f.own_line();
        return Ok(Some(unsafe {
            (
                Pw {
                    name: p,
                    password: p.add(a + 1),
                    uid,
                    gid,
                    gecos: p.add(d + 1),
                    dir: p.add(e + 1),
                    shell: p.add(g + 1),
                },
                used,
                capacity,
            )
        }));
    }
    Ok(None)
}
fn split_group(s: &[u8]) -> Option<([usize; 3], u32)> {
    let [a, b, c] = fields_at::<3>(s)?;
    Some(([a, b, c], number(s.get(b + 1..c)?)?))
}
fn lookup_gr(q: Query<'_>) -> Result<Option<(Gr, usize, usize, usize)>, i32> {
    let _guard = Uncancelled::new();
    let (found, members) = {
        let mut f = File::open(c"/etc/group")?;
        (next_gr(&mut f, &q), f.members)
    };
    match found {
        Ok(None) | Err(2 | 20) => nscd::group(&q, members),
        found => found,
    }
}
fn next_gr(f: &mut File, q: &Query<'_>) -> Result<Option<(Gr, usize, usize, usize)>, i32> {
    while let Some(s) = f.line()? {
        let Some(([a, b, c], gid)) = split_group(s) else {
            continue;
        };
        let matches = q.matches(name_of(s, a), gid);
        let Some(members) = s.get_mut(c + 1..) else {
            continue;
        };
        let n = if members.is_empty() {
            0
        } else {
            members.iter().filter(|&&b| b == b',').count() + 1
        };
        if !matches {
            f.members = n;
            continue;
        }
        let Some(bytes) = n
            .checked_add(1)
            .and_then(|n| n.checked_mul(core::mem::size_of::<Ch>()))
        else {
            return Err(12);
        };
        let out = unsafe { malloc(bytes) }.cast::<Ch>();
        if out.is_null() {
            return Err(12);
        }
        let start = members.as_mut_ptr().cast::<c_char>();
        let mut actual = 0;
        if n != 0 {
            unsafe { out.write(start) };
            let mut i = 1;
            let mut skip = false;
            for (j, p) in members.iter_mut().enumerate() {
                let (sep, next) = comma_at(*p, skip);
                skip = next;
                if sep {
                    *p = 0;
                    unsafe { out.add(i).write(start.add(j + 1)) };
                    i += 1;
                }
            }
            actual = i;
        }
        unsafe { out.add(actual).write(ptr::null_mut()) };
        for i in [a, b, c] {
            if let Some(b) = s.get_mut(i) {
                *b = 0;
            }
        }
        let used = s.len() + 1;
        let capacity = f.capacity;
        let p = f.own_line();
        return Ok(Some(unsafe {
            (
                Gr {
                    name: p,
                    password: p.add(a + 1),
                    gid,
                    members: out,
                },
                used,
                capacity,
                n,
            )
        }));
    }
    Ok(None)
}
fn pw(q: Query<'_>) -> *mut Pw {
    match lookup_pw(q) {
        Ok(Some((p, _, _))) => unsafe {
            free(PW.name.cast());
            (&raw mut PW).write(p);
            &raw mut PW
        },
        Ok(None) => ptr::null_mut(),
        Err(e) => {
            set_errno(e);
            ptr::null_mut()
        }
    }
}
fn gr(q: Query<'_>) -> *mut Gr {
    match lookup_gr(q) {
        Ok(Some((g, _, _, _))) => unsafe {
            free(GR.name.cast());
            free(GR.members.cast());
            (&raw mut GR).write(g);
            &raw mut GR
        },
        Ok(None) => ptr::null_mut(),
        Err(e) => {
            set_errno(e);
            ptr::null_mut()
        }
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller owns the non-reentrant passwd API sequence; name is a readable C string.
pub unsafe extern "C" fn getpwnam(name: *const c_char) -> *mut Pw {
    pw(Query::Name(unsafe { CStr::from_ptr(name) }.to_bytes()))
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller owns the non-reentrant passwd API sequence.
pub unsafe extern "C" fn getpwuid(id: u32) -> *mut Pw {
    pw(Query::Id(id))
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller owns the non-reentrant group API sequence; name is a readable C string.
pub unsafe extern "C" fn getgrnam(name: *const c_char) -> *mut Gr {
    gr(Query::Name(unsafe { CStr::from_ptr(name) }.to_bytes()))
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller owns the non-reentrant group API sequence.
pub unsafe extern "C" fn getgrgid(id: u32) -> *mut Gr {
    gr(Query::Id(id))
}
// The default iterators share their result slots with getpwnam/getpwuid
// and getgrnam/getgrgid respectively, just like the pinned reference.
// Explicit FILE iterators have their own static slots and do not own FILEs.
static mut PW_FILE: *mut c_void = ptr::null_mut();
static mut GR_FILE: *mut c_void = ptr::null_mut();
static mut FPW: Pw = Pw {
    name: ptr::null_mut(),
    password: ptr::null_mut(),
    uid: 0,
    gid: 0,
    gecos: ptr::null_mut(),
    dir: ptr::null_mut(),
    shell: ptr::null_mut(),
};
static mut FGR: Gr = Gr {
    name: ptr::null_mut(),
    password: ptr::null_mut(),
    gid: 0,
    members: ptr::null_mut(),
};
core::arch::global_asm!(
    ".weak endpwent",
    ".set endpwent,setpwent",
    ".weak endgrent",
    ".set endgrent,setgrent"
);
unsafe fn reset_file(slot: *mut *mut c_void) {
    let f = unsafe { slot.replace(ptr::null_mut()) };
    if !f.is_null() {
        unsafe {
            fclose(f);
        }
    }
}
unsafe fn live_file(slot: *mut *mut c_void, path: &CStr) -> *mut c_void {
    let mut f = unsafe { slot.read() };
    if f.is_null() {
        f = unsafe { fopen(path.as_ptr(), c"rbe".as_ptr()) };
        unsafe {
            slot.write(f);
        }
    }
    f
}
unsafe fn iterate_pw(f: *mut c_void, slot: *mut Pw) -> *mut Pw {
    let r = {
        let _guard = Uncancelled::new();
        next_pw(&mut File::borrowed(f), &Query::Any)
    };
    unsafe {
        let prior = (&raw mut (*slot).name).replace(ptr::null_mut());
        free(prior.cast());
        match r {
            Ok(Some((p, _, _))) => {
                slot.write(p);
                slot
            }
            Ok(None) => ptr::null_mut(),
            Err(e) => {
                set_errno(e);
                ptr::null_mut()
            }
        }
    }
}
unsafe fn iterate_gr(f: *mut c_void, slot: *mut Gr) -> *mut Gr {
    let r = {
        let _guard = Uncancelled::new();
        next_gr(&mut File::borrowed(f), &Query::Any)
    };
    unsafe {
        let prior = (&raw mut (*slot).name).replace(ptr::null_mut());
        let members = (&raw mut (*slot).members).replace(ptr::null_mut());
        free(prior.cast());
        free(members.cast());
        match r {
            Ok(Some((g, _, _, _))) => {
                slot.write(g);
                slot
            }
            Ok(None) => ptr::null_mut(),
            Err(e) => {
                set_errno(e);
                ptr::null_mut()
            }
        }
    }
}
/// # Safety
/// Caller serializes use of the non-reentrant default passwd iterator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setpwent() {
    unsafe {
        reset_file(&raw mut PW_FILE);
    }
}
/// # Safety
/// Caller serializes use of the non-reentrant default group iterator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setgrent() {
    unsafe {
        reset_file(&raw mut GR_FILE);
    }
}
/// # Safety
/// Caller serializes use of the iterator and other non-reentrant passwd APIs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getpwent() -> *mut Pw {
    let f = unsafe { live_file(&raw mut PW_FILE, c"/etc/passwd") };
    if f.is_null() {
        ptr::null_mut()
    } else {
        unsafe { iterate_pw(f, &raw mut PW) }
    }
}
/// # Safety
/// Caller serializes use of the iterator and other non-reentrant group APIs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getgrent() -> *mut Gr {
    let f = unsafe { live_file(&raw mut GR_FILE, c"/etc/group") };
    if f.is_null() {
        ptr::null_mut()
    } else {
        unsafe { iterate_gr(f, &raw mut GR) }
    }
}
/// # Safety
/// FILE is live and caller-owned. Serialize use of the non-reentrant
/// returned result, whose storage is invalidated by later calls.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetpwent(f: *mut c_void) -> *mut Pw {
    unsafe { iterate_pw(f, &raw mut FPW) }
}
/// # Safety
/// FILE is live and caller-owned. Serialize use of the non-reentrant
/// returned result, whose storage is invalidated by later calls.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetgrent(f: *mut c_void) -> *mut Gr {
    unsafe { iterate_gr(f, &raw mut FGR) }
}
fn contains_member(members: &[u8], user: &[u8]) -> bool {
    let mut start = 0;
    let mut skip = false;
    for (i, &b) in members.iter().enumerate() {
        let (sep, next) = comma_at(b, skip);
        skip = next;
        if sep {
            if members.get(start..i) == Some(user) {
                return true;
            }
            start = i + 1;
        }
    }
    members.get(start..) == Some(user)
}
#[unsafe(no_mangle)]
/// # Safety
/// User names a readable C string; number is writable; groups holds the initial capacity.
pub unsafe extern "C" fn getgrouplist(
    user: *const c_char,
    gid: u32,
    groups: *mut u32,
    number: *mut i32,
) -> i32 {
    let name = unsafe { CStr::from_ptr(user) };
    let user = name.to_bytes();
    let max = unsafe { number.read() };
    let mut n = 1;
    if max >= 1 {
        unsafe { groups.write(gid) };
    }
    let mut add = |id: u32| {
        let (next, write) = membership_count(n, max);
        if write {
            // SAFETY: `n` is below the capacity.
            unsafe { groups.add(n as usize).write(id) };
        }
        n = next.ok_or(75)?;
        Ok::<(), i32>(())
    };
    let result = (|| {
        let mut cached = nscd::Initial::query(name)?;
        match File::open(c"/etc/group") {
            Ok(mut f) => loop {
                let line = {
                    let _guard = Uncancelled::new();
                    f.line()
                };
                let Some(s) = line? else { break };
                let Some(([_, _, c], id)) = split_group(s) else {
                    continue;
                };
                // The daemon may read the same file. Report a group once.
                for other in cached.ids() {
                    if *other == id {
                        *other = gid;
                    }
                }
                if s.get(c + 1..)
                    .is_some_and(|m| !m.is_empty() && contains_member(m, user))
                {
                    add(id)?;
                }
            },
            Err(2 | 20) => {}
            Err(e) => return Err(e),
        }
        for id in cached.ids() {
            if *id != gid {
                add(*id)?;
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        set_errno(e);
        return -1;
    }
    unsafe { number.write(n) };
    if n > max { -1 } else { n }
}

// All original pointers refer into the same getline allocation. The copied
// payload includes every initialized field terminator and never reads spare
// getline allocation bytes.
unsafe fn relocated(base: Ch, p: Ch, dst: Ch) -> Ch {
    unsafe { dst.add(p.offset_from(base) as usize) }
}
unsafe fn pw_r(q: Query<'_>, out: *mut Pw, buf: Ch, size: usize, res: *mut *mut Pw) -> i32 {
    unsafe { res.write(ptr::null_mut()) };
    let e = match lookup_pw(q) {
        Ok(Some((mut p, used, capacity))) => {
            let base = p.name;
            let e = if copy_room(used, capacity, size) {
                unsafe {
                    ptr::copy_nonoverlapping(base, buf, used);
                    p.name = buf;
                    p.password = relocated(base, p.password, buf);
                    p.gecos = relocated(base, p.gecos, buf);
                    p.dir = relocated(base, p.dir, buf);
                    p.shell = relocated(base, p.shell, buf);
                    out.write(p);
                    res.write(out);
                }
                0
            } else {
                34
            };
            unsafe { free(base.cast()) };
            e
        }
        Ok(None) => 0,
        Err(e) => e,
    };
    if e != 0 {
        set_errno(e);
    }
    e
}
unsafe fn gr_r(q: Query<'_>, out: *mut Gr, buf: Ch, size: usize, res: *mut *mut Gr) -> i32 {
    unsafe { res.write(ptr::null_mut()) };
    let e = match lookup_gr(q) {
        Ok(Some((mut g, used, capacity, count))) => {
            let (base, list) = (g.name, g.members);
            let e = if let Some((padding, bytes)) =
                group_room(capacity, count, size, buf.addr() % 16)
                && used <= capacity
            {
                unsafe {
                    let slots = buf.add(padding).cast::<Ch>();
                    let dst = buf.add(padding + bytes);
                    ptr::copy_nonoverlapping(base, dst, used);
                    let mut i = 0;
                    while i <= count {
                        let p = list.add(i).read();
                        if p.is_null() {
                            slots.add(i).write(ptr::null_mut());
                            break;
                        }
                        slots.add(i).write(relocated(base, p, dst));
                        i += 1;
                    }
                    g.name = dst;
                    g.password = relocated(base, g.password, dst);
                    g.members = slots;
                    out.write(g);
                    res.write(out);
                }
                0
            } else {
                34
            };
            unsafe {
                free(base.cast());
                free(list.cast());
            }
            e
        }
        Ok(None) => 0,
        Err(e) => e,
    };
    if e != 0 {
        set_errno(e);
    }
    e
}
macro_rules! lookup_r {
    ($name:ident,$id:ident,$t:ty,$f:ident) => {
        #[unsafe(no_mangle)]
        #[doc="# Safety\nName is a valid C string; outputs and buffer are independent writable native objects."]
        pub unsafe extern "C" fn $name(name:*const c_char,out:*mut $t,buf:Ch,size:usize,res:*mut *mut $t)->i32 {
            unsafe {$f(Query::Name(CStr::from_ptr(name).to_bytes()),out,buf,size,res)}
        }
        #[unsafe(no_mangle)]
        #[doc="# Safety\nOutputs and buffer are independent writable native objects."]
        pub unsafe extern "C" fn $id(id:u32,out:*mut $t,buf:Ch,size:usize,res:*mut *mut $t)->i32 {
            unsafe {$f(Query::Id(id),out,buf,size,res)}
        }
    }
}
lookup_r!(getpwnam_r, getpwuid_r, Pw, pw_r);
lookup_r!(getgrnam_r, getgrgid_r, Gr, gr_r);

unsafe extern "C" {
    fn fprintf(f: *mut c_void, fmt: *const c_char, ...) -> i32;
    fn fputc(c: i32, f: *mut c_void) -> i32;
    fn flockfile(f: *mut c_void);
    fn funlockfile(f: *mut c_void);
}
verus! {
fn output_status(n:i32)->(r:i32)
 ensures r==if n<0{-1i32}else{0i32}
{if n<0{-1}else{0}}
fn member_separator(first:bool)->(r:u8)
 ensures r==if first{0u8}else{44u8}
{if first{0}else{b','}}
}

/// # Safety
/// The record and its terminated strings, and the native writable FILE,
/// must remain live for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn putpwent(record: *const Pw, f: *mut c_void) -> i32 {
    let p = unsafe { &*record };
    output_status(unsafe {
        fprintf(
            f,
            c"%s:%s:%u:%u:%s:%s:%s\n".as_ptr(),
            p.name,
            p.password,
            p.uid,
            p.gid,
            p.gecos,
            p.dir,
            p.shell,
        )
    })
}

/// # Safety
/// An optional member vector must be NULL-terminated. The record and FILE
/// obey the same lifetime rules as putpwent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn putgrent(record: *const Gr, f: *mut c_void) -> i32 {
    let g = unsafe { &*record };
    unsafe { flockfile(f) };
    let result = (|| unsafe {
        let head = fprintf(f, c"%s:%s:%u:".as_ptr(), g.name, g.password, g.gid);
        if head < 0 {
            return head;
        }
        let mut members = g.members;
        let mut first = true;
        while !members.is_null() {
            let p = members.read();
            if p.is_null() {
                break;
            }
            let sep = if member_separator(first) == 0 {
                c""
            } else {
                c","
            };
            let r = fprintf(f, c"%s%s".as_ptr(), sep.as_ptr(), p);
            if r < 0 {
                return r;
            }
            first = false;
            members = members.add(1);
        }
        fputc(i32::from(b'\n'), f)
    })();
    unsafe { funlockfile(f) };
    output_status(result)
}

struct ShellCursor {
    stream: *mut c_void,
    line: Ch,
    capacity: usize,
}
static mut SHELL_CURSOR: ShellCursor = ShellCursor {
    stream: ptr::null_mut(),
    line: ptr::null_mut(),
    capacity: 0,
};
static SHELL_FALLBACK: &[u8] = b"/bin/sh\n/bin/csh\n";

// Uses the existing stream if open: setusershell in the pinned profile
// does not rewind it. fmemopen uses immutable bytes in read-only mode.
unsafe fn shell_stream(state: *mut ShellCursor) -> *mut c_void {
    let slot = unsafe { &raw mut (*state).stream };
    let existing = unsafe { slot.read() };
    if !shell_transition(true, !existing.is_null()) {
        return existing;
    }
    let f = unsafe { live_file(slot, c"/etc/shells") };
    if !f.is_null() {
        return f;
    }
    let fallback = unsafe {
        fmemopen(
            SHELL_FALLBACK.as_ptr().cast_mut().cast(),
            SHELL_FALLBACK.len(),
            c"rb".as_ptr(),
        )
    };
    unsafe { slot.write(fallback) };
    fallback
}

/// # Safety
/// Caller serializes use of the process-wide shell iterator and returned line.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setusershell() {
    unsafe { shell_stream(&raw mut SHELL_CURSOR) };
}

/// # Safety
/// Caller serializes use of the process-wide shell iterator and returned line.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn endusershell() {
    // Close only the stream. The persistent getline allocation is reused
    // across reopen, as for the pinned iterator.
    let slot = unsafe { &raw mut SHELL_CURSOR.stream };
    if shell_transition(false, !unsafe { slot.read() }.is_null()) {
        unsafe { reset_file(slot) };
    }
}

/// # Safety
/// Caller serializes use of the process-wide shell iterator and returned
/// line. The returned storage may be replaced by a later iterator call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getusershell() -> Ch {
    let state = &raw mut SHELL_CURSOR;
    let f = unsafe { shell_stream(state) };
    if f.is_null() {
        return ptr::null_mut();
    }
    loop {
        let got = unsafe { getline(&raw mut (*state).line, &raw mut (*state).capacity, f) };
        let Some(last) = shell_line_extent(got, unsafe { (*state).capacity }) else {
            return ptr::null_mut();
        };
        let p = unsafe { (*state).line }.cast::<u8>();
        if p.is_null() {
            return ptr::null_mut();
        }
        let (keep, strip) = unsafe { shell_line_route(p.read(), p.add(last).read()) };
        if !keep {
            continue;
        }
        if strip {
            unsafe { p.add(last).write(0) };
        }
        return p.cast();
    }
}
mod caller_shadow;
mod reference_empty;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
