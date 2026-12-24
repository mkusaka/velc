//! The wide scanf family, with the order of effects of musl. Numbers are read
//! as bytes by the narrow scanner. Formats, arguments and destinations are the
//! caller's obligation.
use super::{VaList, c_void, ptr};
use vstd::prelude::*;
const ENOMEM: i32 = 12;
const WEOF: u32 = u32::MAX;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn fwide(p: *const c_void, mode: i32) -> i32;
    fn __fgetwc_unlocked(p: *const c_void) -> u32;
    fn ungetwc(c: u32, p: *const c_void) -> u32;
    fn __velc_wscan_unget(c: i32, p: *const c_void);
    fn iswspace(c: u32) -> i32;
    fn wctomb(out: *mut u8, c: i32) -> i32;
    static stdin: *const c_void;
    fn __velc_scan_wide_number(
        f: *const c_void,
        width: usize,
        t: u8,
        size: u8,
        dst: *mut u8,
        count: *mut usize,
    ) -> i32;
}
verus! {
/// Append a digit to a field width, which stops at the largest int.
fn width_digit(w:usize,d:u8)->(r:usize)
    requires w<=i32::MAX,d<=9
    ensures r<=i32::MAX,
      r==if w*10+d<=i32::MAX{w*10+d}else{i32::MAX as int}
{
    let x=w as u64*10+d as u64;
    if x<=i32::MAX as u64{x as usize}else{i32::MAX as usize}
}
/// Whether `lo-hi` names `c`: the upper end does even if the range is empty.
fn set_contains(lo:u32,hi:u32,c:u32)->(r:bool)
    ensures r==(lo<=c<=hi || c==hi)
{lo<=c&&c<=hi||c==hi}
fn disposition(matches:i32,input_failure:bool)->(r:i32)
    ensures r==if matches==0&&input_failure{-1i32}else{matches}
{if matches==0&&input_failure{-1}else{matches}}
/// Bytes that %n stores: none for `L`.
#[inline(always)]
fn count_lane(size:u8)->(r:u8)
 ensures r==if size==1{1u8}else if size==2{2u8}else if size==0{4u8}else if size==5{0u8}else{8u8}
{match size {1=>1,2=>2,0=>4,5=>0,_=>8}}
fn text_extent(n:u64, wide:bool)->(r:Option<u64>)
 ensures r.is_some() <==> n>0 && ((wide && n<=2305843009213693951)||(!wide && n<=i64::MAX)),
   r.is_some() ==> r.unwrap()<=i64::MAX &&
     r.unwrap() as int==if wide {4*n as int}else{n as int}
{
 if n==0 || n>i64::MAX as u64 {return None;}
 if wide {
   if n>2305843009213693951 {None}else{Some(n*4)}
 }else{Some(n)}
}
fn text_growth(cap:u64,need:u64)->(r:u64)
 requires cap<=i64::MAX, need<=i64::MAX
 ensures r>=cap, r>=need, r<=i64::MAX,
   need>cap && 2*cap+1>=need && 2*cap+1<=i64::MAX ==> r==2*cap+1
{
 if need<=cap {cap}
 else if cap<=(i64::MAX as u64-1)/2 && 2*cap+1>=need {2*cap+1}
 else {need}
}
/// Units of new storage: one more than a counted item, or 31.
fn text_room(counted:bool,limit:usize)->(r:usize)
 requires limit<=i32::MAX
 ensures r==if counted{limit+1}else{31int}
{if counted{limit+1}else{31}}
/// Whether narrow storage grows after a character: once another one of four
/// bytes would not fit. The first two sizes, below four, are exact.
fn text_low(cap:usize,used:usize)->(r:bool)
 ensures r==(cap>=4 && used+4>cap)
{cap>=4 && used>cap-4}
}
/// Why a scan stops: only the first one can make the result -1.
enum Fail {
    Input,
    Match,
}
#[derive(Clone, Copy)]
struct Fmt(*const i32);
impl Fmt {
    fn at(self) -> u32 {
        unsafe { self.0.read() as u32 }
    }
    /// The next character, which is kept if it is the terminator.
    fn next(&mut self) -> u32 {
        let c = self.at();
        if c != 0 {
            self.0 = self.0.wrapping_add(1);
        }
        c
    }
    fn accept(&mut self, c: u8) -> bool {
        let yes = self.at() == u32::from(c);
        if yes {
            self.0 = self.0.wrapping_add(1);
        }
        yes
    }
    fn digit(self) -> Option<u8> {
        let c = self.at();
        (48..=57).contains(&c).then(|| (c - 48) as u8)
    }
}
fn space(c: u32) -> bool {
    unsafe { iswspace(c) != 0 }
}
struct Spec {
    /// An argument by number, counted from the next one, which stays next.
    position: Option<u8>,
    discard: bool,
    width: usize,
    allocate: bool,
    size: u8, // 0 plain, 1 hh, 2 h, 3 l/z/t, 4 ll/j, 5 L
    code: u8,
}
impl Spec {
    fn parse(f: &mut Fmt) -> Option<Self> {
        let discard = f.accept(b'*');
        let mut position = None;
        if !discard && let Some(d) = f.digit() {
            let mut probe = Fmt(f.0.wrapping_add(1));
            if probe.accept(b'$') {
                position = Some(d);
                *f = probe;
            }
        }
        let mut width = 0;
        while let Some(d) = f.digit() {
            width = width_digit(width, d);
            f.next();
        }
        let allocate = f.accept(b'm');
        let mut size = if f.accept(b'h') {
            if f.accept(b'h') { 1 } else { 2 }
        } else if f.accept(b'l') {
            if f.accept(b'l') { 4 } else { 3 }
        } else if f.accept(b'j') {
            4
        } else if f.accept(b'z') || f.accept(b't') {
            3
        } else if f.accept(b'L') {
            5
        } else {
            0
        };
        // Zero, a character without a conversion, fails later than this if a
        // length is in front of it.
        let mut code = u8::try_from(f.next()).unwrap_or(0);
        if matches!(code, b'S' | b'C') {
            code |= 32;
            size = 3;
        }
        if !matches!(
            code,
            b'd' | b'i'
                | b'o'
                | b'u'
                | b'x'
                | b'X'
                | b'p'
                | b'n'
                | b's'
                | b'c'
                | b'['
                | b'a'
                | b'A'
                | b'e'
                | b'E'
                | b'f'
                | b'F'
                | b'g'
                | b'G'
        ) {
            if size == 0 {
                return None;
            }
            code = 0;
        }
        Some(Self {
            position,
            discard,
            width,
            allocate,
            size,
            code,
        })
    }
}
/// What a text item admits.
enum Set {
    All,
    Solid,
    /// The text of a set, and whether it is inverted.
    Listed(Fmt, bool),
}
impl Set {
    /// Take the text of a set, whose first character never ends it.
    fn parse(f: &mut Fmt) -> Option<Self> {
        let invert = f.accept(b'^');
        let set = Self::Listed(*f, invert);
        f.accept(b']');
        loop {
            match f.next() {
                0 => return None,
                93 => return Some(set),
                _ => {}
            }
        }
    }
    fn contains(&self, c: u32) -> bool {
        let (mut f, invert) = match *self {
            Self::All => return true,
            Self::Solid => return !space(c),
            Self::Listed(f, invert) => (f, invert),
        };
        let mut before = f.next();
        let mut found = before == c;
        while !found && f.at() != 93 {
            let low = before;
            before = f.next();
            found = if before == 45 && f.at() != 93 {
                before = f.next();
                set_contains(low, before, c)
            } else {
                before == c
            };
        }
        found != invert
    }
}
struct Input(*const c_void);
impl Input {
    fn get(&self) -> u32 {
        unsafe { __fgetwc_unlocked(self.0) }
    }
    /// Return the character of the last `get`. For ASCII musl moves its cursor
    /// back, which keeps the status of the stream.
    fn unget(&self, c: u32) {
        unsafe {
            if c < 128 {
                __velc_wscan_unget(c as i32, self.0);
            } else if c != WEOF {
                ungetwc(c, self.0);
            }
        }
    }
    /// Skip blanks, counting them. Returns the next character, already taken.
    fn solid(&self, read: &mut usize) -> u32 {
        loop {
            let c = self.get();
            if !space(c) {
                return c;
            }
            *read += 1;
        }
    }
}
unsafe fn store_count(dst: *mut u8, size: u8, n: usize) {
    if !dst.is_null() {
        unsafe {
            match count_lane(size) {
                0 => {}
                1 => dst.write(n as u8),
                2 => dst.cast::<u16>().write(n as u16),
                4 => dst.cast::<u32>().write(n as u32),
                _ => dst.cast::<usize>().write(n),
            }
        }
    }
}
/// Where the units go: nowhere (null), the caller's array, or storage of `cap`
/// units that is freed unless it is published.
struct Room {
    p: *mut u8,
    cap: usize,
    used: usize,
    wide: bool,
}
impl Drop for Room {
    #[inline(always)]
    fn drop(&mut self) {
        if self.cap != 0 {
            unsafe { free(self.p.cast()) };
        }
    }
}
impl Room {
    fn reserve(&mut self, need: usize) -> Result<(), Fail> {
        if need <= self.cap {
            return Ok(());
        }
        let cap = text_growth(self.cap as u64, need as u64);
        let p = match text_extent(cap, self.wide) {
            None => {
                super::super::streams::errno(ENOMEM);
                ptr::null_mut()
            }
            Some(bytes) if self.p.is_null() => unsafe { malloc(bytes as usize) },
            Some(bytes) => unsafe { realloc(self.p.cast(), bytes as usize) },
        };
        if p.is_null() {
            return Err(Fail::Input);
        }
        self.p = p.cast();
        self.cap = cap as usize;
        Ok(())
    }
    fn write_wide(&self, c: u32) {
        // SAFETY: the caller's array suits the item, and storage has room.
        unsafe { self.p.cast::<u32>().add(self.used).write(c) };
    }
    fn push(&mut self, c: u32) -> Result<(), Fail> {
        let owned = self.cap != 0;
        if self.wide {
            if !self.p.is_null() {
                self.write_wide(c);
                self.used += 1;
                if self.used == self.cap {
                    self.reserve(self.cap + 1)?;
                }
            }
            return Ok(());
        }
        // A character without an encoding fails even if nothing is stored.
        let mut text = [0u8; 4];
        let n = unsafe { wctomb(text.as_mut_ptr(), c as i32) };
        let n = usize::try_from(n).map_err(|_| Fail::Input)?.min(4);
        if self.p.is_null() {
            return Ok(());
        }
        if owned {
            // musl writes past the end of storage below four bytes.
            self.reserve(self.used + n)?;
        }
        unsafe { ptr::copy_nonoverlapping(text.as_ptr(), self.p.add(self.used), n) };
        self.used += n;
        if owned && text_low(self.cap, self.used) {
            self.reserve(self.cap + 1)?;
        }
        Ok(())
    }
}
fn text(f: &Input, spec: &Spec, set: &Set, dst: *mut u8) -> Result<usize, Fail> {
    let single = spec.code == b'c';
    let limit = spec.width.max(usize::from(single));
    let allocate = spec.allocate && !dst.is_null();
    let stored = matches!(spec.size, 0 | 3) && !allocate;
    let mut room = Room {
        p: if stored { dst } else { ptr::null_mut() },
        cap: 0,
        used: 0,
        wide: spec.size == 3,
    };
    if allocate {
        room.reserve(text_room(single, limit))?;
    }
    let mut count = 0;
    while limit == 0 || count < limit {
        let c = f.get();
        if c == WEOF || !set.contains(c) {
            f.unget(c);
            if single || count == 0 {
                return Err(Fail::Match);
            }
            break;
        }
        room.push(c)?;
        count += 1;
    }
    if !single && !room.p.is_null() {
        if room.wide {
            room.write_wide(0);
        } else {
            unsafe { room.p.add(room.used).write(0) };
        }
    }
    if allocate {
        room.cap = 0;
        unsafe { dst.cast::<*mut u8>().write(room.p) };
    }
    Ok(count)
}

fn run(f: &Input, mut fmt: Fmt, args: &mut VaList, matches: &mut i32) -> Result<(), Fail> {
    let mut read = 0;
    while fmt.at() != 0 {
        let ch = fmt.next();
        if space(ch) {
            while space(fmt.at()) {
                fmt.next();
            }
            f.unget(f.solid(&mut read));
            continue;
        }
        if ch != 37 || fmt.at() == 37 {
            let c = if ch == 37 {
                fmt.next();
                f.solid(&mut read)
            } else {
                f.get()
            };
            if c != ch {
                f.unget(c);
                return Err(if c == WEOF { Fail::Input } else { Fail::Match });
            }
            read += 1;
            continue;
        }
        let spec = Spec::parse(&mut fmt).ok_or(Fail::Input)?;
        // The format promises these pointer arguments.
        let dst = if spec.discard {
            Ok(ptr::null())
        } else if let Some(position) = spec.position {
            let mut args = *args;
            for _ in 1..position {
                let _ = args.pointer();
            }
            args.pointer()
        } else {
            args.pointer()
        };
        let dst = dst.map_err(|_| Fail::Input)?.cast_mut();
        if spec.code == b'n' {
            unsafe { store_count(dst, spec.size, read) };
            continue;
        }
        let c = if matches!(spec.code, b'c' | b'[') {
            f.get()
        } else {
            f.solid(&mut read)
        };
        if c == WEOF {
            return Err(Fail::Input);
        }
        f.unget(c);
        let set = match spec.code {
            0 => return Err(Fail::Input),
            b'c' => Some(Set::All),
            b's' => Some(Set::Solid),
            b'[' => Some(Set::parse(&mut fmt).ok_or(Fail::Input)?),
            _ => None,
        };
        read += if let Some(set) = set {
            text(f, &spec, &set, dst)?
        } else {
            let mut count = 0;
            match unsafe {
                __velc_scan_wide_number(f.0, spec.width, spec.code, spec.size, dst, &mut count)
            } {
                1 => count,
                0 => return Err(Fail::Match),
                _ => return Err(Fail::Input),
            }
        };
        if !dst.is_null() {
            *matches = matches.wrapping_add(1);
        }
    }
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vfwscanf(f: *const c_void, fmt: *const i32, args: *const VaList) -> i32 {
    let _locked = unsafe { crate::streams::locked(f) };
    unsafe { fwide(f, 1) };
    let mut matches = 0;
    let end = run(
        &Input(f),
        Fmt(fmt),
        &mut unsafe { args.read() },
        &mut matches,
    );
    disposition(matches, matches!(end, Err(Fail::Input)))
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vwscanf(fmt: *const i32, args: *const VaList) -> i32 {
    unsafe { vfwscanf(stdin, fmt, args) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vswscanf(src: *const i32, fmt: *const i32, args: *const VaList) -> i32 {
    unsafe { crate::streams::with_scan_source(src, |f| vfwscanf(f, fmt, args)) }
}
