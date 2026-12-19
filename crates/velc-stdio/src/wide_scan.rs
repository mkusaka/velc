//! Locked wide input and its native numeric-byte subcursor. Caller guarantees
//! lifetime, matching argument types, and enough destination memory.
use super::{VaList, c_void, fail, ptr};
use vstd::prelude::*;
const EOVERFLOW: i32 = 75;
const ENOMEM: i32 = 12;
const EINVAL: i32 = 22;
const ENOTSUP: i32 = 95;
const EBADF: i32 = 9;
const WEOF: u32 = u32::MAX;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn fwide(p: *const c_void, mode: i32) -> i32;
    fn fgetwc(p: *const c_void) -> u32;
    fn ungetwc(c: u32, p: *const c_void) -> u32;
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
fn width_digit(w:usize,d:u8)->(r:Option<usize>)
    requires d<=9,
    ensures r.is_some()==(w as int * 10 + d <= i32::MAX),
      r.is_some() ==> r.unwrap() as int == w as int * 10+d
{
    let d=d as usize;
    if w>((i32::MAX as usize)-d)/10 {None} else {Some(w*10+d)}
}
fn count_delta(count:usize,delta:usize)->(r:Option<usize>)
    ensures r.is_some()==(count as int+delta<=isize::MAX),
      r.is_some() ==> r.unwrap() as int==count as int+delta
{
    if delta>isize::MAX as usize || count>(isize::MAX as usize)-delta {None}
    else {Some(count+delta)}
}
fn set_contains(lo:u32,hi:u32,c:u32)->(r:bool)
    ensures r==(lo<=c<=hi)
{lo<=c&&c<=hi}
fn disposition(matches:i32,input_failure:bool)->(r:i32)
    ensures r==if matches==0&&input_failure{-1i32}else{matches}
{if matches==0&&input_failure{-1}else{matches}}
}
#[derive(Clone, Copy)]
struct Fmt(*const i32);
impl Fmt {
    fn at(self) -> u32 {
        unsafe { self.0.read() as u32 }
    }
    fn next(&mut self) -> u32 {
        let b = self.at();
        if b != 0 {
            self.0 = unsafe { self.0.add(1) };
        }
        b
    }
}
fn space(c: u32) -> bool {
    unsafe { iswspace(c) != 0 }
}
fn digit(c: u32) -> Option<u8> {
    (48..=57).contains(&c).then(|| (c - 48) as u8)
}
struct Spec {
    width: usize,
    code: u8,
    size: u8, // 0 plain, 1 hh, 2 h, 3 l, 4 ll/j/z/t, 5 L
    discard: bool,
    allocate: bool,
    index: u8,
    set: Option<(Fmt, bool)>,
}
impl Spec {
    fn parse(f: &mut Fmt) -> Result<Self, i32> {
        let discard = f.at() == 42;
        if discard {
            f.next();
        }
        let mut probe = *f;
        let mut index = 0;
        let first = probe.next();
        if !discard && probe.at() == 36 {
            index = digit(first).filter(|d| *d != 0).ok_or(EINVAL)?;
            probe.next();
            *f = probe;
        }
        let mut width = 0;
        while let Some(d) = digit(f.at()) {
            f.next();
            width = width_digit(width, d).ok_or(EOVERFLOW)?;
        }
        let allocate = f.at() == 109;
        if allocate {
            f.next();
        }
        let mut size = match f.at() {
            104 => {
                f.next();
                if f.at() == 104 {
                    f.next();
                    1
                } else {
                    2
                }
            }
            108 => {
                f.next();
                if f.at() == 108 {
                    f.next();
                    4
                } else {
                    3
                }
            }
            106 | 122 | 116 => {
                f.next();
                4
            }
            76 => {
                f.next();
                5
            }
            _ => 0,
        };
        let mut code = u8::try_from(f.next()).map_err(|_| EINVAL)?;
        if matches!(code, b'S' | b'C') {
            size = 3;
            code |= 32;
        }
        if allocate && (!matches!(code, b'c' | b's' | b'[') || index != 0) {
            return Err(ENOTSUP);
        }
        let set = if code == b'[' {
            let invert = f.at() == 94;
            if invert {
                f.next();
            }
            let at = *f;
            if f.at() == 93 {
                f.next();
            }
            while !matches!(f.at(), 0 | 93) {
                f.next();
            }
            if f.next() != 93 {
                return Err(EINVAL);
            }
            Some((at, invert))
        } else {
            None
        };
        match code {
            b'[' | b's' | b'c' if size == 0 || size == 3 => {}
            b'p' if size == 0 => {}
            b'd' | b'i' | b'o' | b'u' | b'x' | b'X' | b'n' if size < 5 => {}
            b'a' | b'e' | b'f' | b'g' | b'A' | b'E' | b'F' | b'G' if matches!(size, 0 | 3 | 5) => {}
            _ => return Err(EINVAL),
        }
        Ok(Self {
            width,
            code,
            size,
            discard,
            allocate,
            index,
            set,
        })
    }
    fn matches(&self, c: u32) -> bool {
        if c == WEOF {
            return false;
        }
        if let Some((mut f, invert)) = self.set {
            let mut lo = f.next();
            if lo == 93 {
                if c == lo {
                    return !invert;
                }
                lo = f.next();
            }
            while lo != 93 {
                if c == lo {
                    return !invert;
                }
                let mut probe = f;
                if probe.next() == 45 && probe.at() != 93 {
                    let hi = probe.next();
                    if set_contains(lo, hi, c) {
                        return !invert;
                    }
                    f = probe;
                }
                lo = f.next();
            }
            invert
        } else {
            self.code == b'c' || !space(c)
        }
    }
}
struct Cursor {
    f: *const c_void,
    n: usize,
    pending: Option<u32>,
}
impl Cursor {
    fn peek(&mut self) -> u32 {
        *self
            .pending
            .get_or_insert_with(|| unsafe { fgetwc(self.f) })
    }
    fn take(&mut self, delta: usize) -> Result<(), i32> {
        self.n = count_delta(self.n, delta).ok_or(EOVERFLOW)?;
        self.pending = None;
        Ok(())
    }
    fn skip(&mut self) -> Result<(), i32> {
        while space(self.peek()) {
            self.take(1)?;
        }
        Ok(())
    }
    #[inline(always)]
    fn return_pending(&mut self) {
        if let Some(c) = self.pending.take().filter(|&c| c != WEOF) {
            unsafe {
                ungetwc(c, self.f);
            }
        }
    }
}
impl Drop for Cursor {
    #[inline(always)]
    fn drop(&mut self) {
        self.return_pending();
    }
}
verus! {
#[inline(always)]
fn count_lane(size:u8)->(r:u8)
 ensures r==if size==1{1u8}else if size==2{2u8}else if size==0{4u8}else{8u8}
{match size {1=>1,2=>2,0=>4,_=>8}}
#[inline(always)]
fn text_progress(chars:usize,stored:usize,wide:bool,encoded:usize,assigned:bool)->(r:Option<(usize,usize)>)
 ensures r.is_some() ==> r.unwrap().0 as int==chars as int+1 &&
      r.unwrap().1 as int==stored as int+(if !assigned{0int}else if wide{1int}else{encoded as int}),
   r.is_some() ==> r.unwrap().0<=isize::MAX && r.unwrap().1<=isize::MAX,
   r.is_some() <==> chars<isize::MAX && (wide || 1<=encoded<=4) &&
      stored as int+(if !assigned{0int}else if wide{1int}else{encoded as int})<=isize::MAX
{
 if !wide && !matches!(encoded,1..=4) {return None;}
 let units=if !assigned{0}else if wide{1}else{encoded};
 match (count_delta(chars,1),count_delta(stored,units)){
    (Some(next),Some(end))=>Some((next,end)),
    _=>None,
 }
}
}
unsafe fn store_count(dst: *mut u8, size: u8, n: usize) {
    if !dst.is_null() {
        unsafe {
            match count_lane(size) {
                1 => dst.write(n as u8),
                2 => dst.cast::<u16>().write(n as u16),
                4 => dst.cast::<u32>().write(n as u32),
                _ => dst.cast::<usize>().write(n),
            }
        }
    }
}
verus! {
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
 ensures r>=cap, r>=need, r<=i64::MAX
{
 if need<=cap {cap}
 else if cap<=(i64::MAX as u64-1)/2 && 2*cap+1>=need {2*cap+1}
 else {need}
}
}
struct ScanTextHeap {
    p: *mut u8,
    cap: usize,
    wide: bool,
}
impl Drop for ScanTextHeap {
    #[inline(always)]
    fn drop(&mut self) {
        if !self.p.is_null() {
            unsafe { free(self.p.cast()) };
        }
    }
}
impl ScanTextHeap {
    #[inline(always)]
    fn reserve(&mut self, need: usize) -> Result<(), i32> {
        if need <= self.cap {
            return Ok(());
        }
        let cap = text_growth(self.cap as u64, need as u64);
        let bytes = text_extent(cap, self.wide).ok_or(EOVERFLOW)? as usize;
        let p = if self.p.is_null() {
            unsafe { malloc(bytes) }
        } else {
            unsafe { realloc(self.p.cast(), bytes) }
        };
        if p.is_null() {
            return Err(ENOMEM);
        }
        self.p = p.cast();
        self.cap = cap as usize;
        Ok(())
    }
}
fn text(cur: &mut Cursor, spec: &Spec, dst: *mut u8) -> Result<bool, i32> {
    let n = if spec.width == 0 && spec.code == b'c' {
        1
    } else {
        spec.width
    };
    let wide = spec.size == 3;
    let allocate = spec.allocate && !dst.is_null();
    let mut heap = ScanTextHeap {
        p: ptr::null_mut(),
        cap: 0,
        wide,
    };
    if allocate {
        heap.reserve(if spec.code == b'c' {
            count_delta(n, 1).ok_or(EOVERFLOW)?
        } else {
            31
        })?;
    }
    let mut k = 0;
    let mut out = 0;
    while (n == 0 || k < n) && spec.matches(cur.peek()) {
        let c = cur.peek() as i32;
        let mut scratch = [0u8; 4];
        let count = if wide {
            1
        } else {
            let bytes = unsafe { wctomb(scratch.as_mut_ptr(), c) };
            if !(1..=4).contains(&bytes) {
                return Err(84);
            }
            bytes as usize
        };
        cur.take(1)?;
        let (next, end) = text_progress(k, out, wide, count, !dst.is_null()).ok_or(EOVERFLOW)?;
        k = next;
        if !dst.is_null() {
            let mut dest = dst;
            if allocate {
                heap.reserve(end)?;
                dest = heap.p;
            }
            unsafe {
                if wide {
                    dest.cast::<i32>().add(out).write(c);
                } else {
                    ptr::copy_nonoverlapping(scratch.as_ptr(), dest.add(out), count);
                }
            }
            out = end;
            if allocate
                && if wide {
                    out == heap.cap
                } else {
                    out > heap.cap.saturating_sub(4)
                }
            {
                heap.reserve(count_delta(heap.cap, 1).ok_or(EOVERFLOW)?)?;
            }
        }
    }
    if k == 0 || (spec.code == b'c' && k != n) {
        return Ok(false);
    }
    if !dst.is_null() {
        if spec.code != b'c' {
            let mut dest = dst;
            if allocate {
                heap.reserve(count_delta(out, 1).ok_or(EOVERFLOW)?)?;
                dest = heap.p;
            }
            unsafe {
                if wide {
                    dest.cast::<i32>().add(out).write(0);
                } else {
                    dest.add(out).write(0);
                }
            }
        }
        if allocate {
            unsafe {
                dst.cast::<*mut u8>().write(heap.p);
            }
            heap.p = ptr::null_mut();
        }
    }
    Ok(true)
}

fn run(cur: &mut Cursor, mut f: Fmt, mut args: VaList, matches: &mut i32) -> Result<bool, i32> {
    let original = args;
    while f.at() != 0 {
        let ch = f.next();
        if space(ch) {
            cur.skip()?;
            continue;
        }
        if ch != 37 || f.at() == 37 {
            if ch == 37 {
                f.next();
                cur.skip()?;
            }
            if cur.peek() != ch {
                return Ok(cur.peek() == WEOF);
            }
            cur.take(1)?;
            continue;
        }
        let spec = Spec::parse(&mut f)?;
        let dst = if spec.discard {
            ptr::null_mut()
        } else if spec.index != 0 {
            let mut copy = original;
            for _ in 1..spec.index {
                copy.pointer()?;
            }
            copy.pointer()?.cast_mut()
        } else {
            args.pointer()?.cast_mut()
        };
        if spec.code == b'n' {
            unsafe {
                store_count(dst, spec.size, cur.n);
            };
            continue;
        }
        if !matches!(spec.code, b'c' | b'[') {
            cur.skip()?;
        }
        if cur.peek() == WEOF {
            return Ok(true);
        }
        if matches!(spec.code, b'c' | b's' | b'[') {
            if !text(cur, &spec, dst)? {
                return Ok(false);
            }
        } else {
            cur.return_pending();
            let mut count = 0;
            let result = unsafe {
                __velc_scan_wide_number(cur.f, spec.width, spec.code, spec.size, dst, &mut count)
            };
            if result <= 0 {
                return Ok(result < 0);
            }
            cur.take(count)?;
        }
        if !spec.discard {
            *matches = matches.checked_add(1).ok_or(EOVERFLOW)?;
        }
    }
    Ok(false)
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vfwscanf(f: *const c_void, fmt: *const i32, args: *const VaList) -> i32 {
    if f.is_null() {
        return fail(EBADF, -1);
    }
    let _guard = unsafe { crate::streams::stream_guard(f) };
    if unsafe { fwide(f, 1) } <= 0 {
        return fail(EINVAL, -1);
    }
    let mut matching = 0;
    let mut cursor = Cursor {
        f,
        n: 0,
        pending: None,
    };
    match run(&mut cursor, Fmt(fmt), unsafe { args.read() }, &mut matching) {
        Ok(input) => disposition(matching, input),
        Err(e) => fail(e, disposition(matching, true)),
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vwscanf(fmt: *const i32, args: *const VaList) -> i32 {
    unsafe { vfwscanf(stdin, fmt, args) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn vswscanf(src: *const i32, fmt: *const i32, args: *const VaList) -> i32 {
    unsafe { crate::streams::with_scan_source(src, |f| vfwscanf(f, fmt, args)) }
}
