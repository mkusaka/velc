//! Oriented FILE I/O, sharing the same locked byte transport and verified
//! explicit-locale encoding core. As for existing unlocked operations, the
//! caller must serialize external unlocked access and lifetime changes.
#![allow(clippy::manual_range_contains)]
use super::*;
use vstd::prelude::*;
const WEOF: u32 = u32::MAX;
const EILSEQ: i32 = 84;
const DEC_BAD: usize = usize::MAX;
const DEC_MORE: usize = usize::MAX - 1;
const BUFSIZ: usize = 1024;
unsafe extern "C" {
    fn __ctype_get_mb_cur_max() -> usize;
    fn __velc_stream_mb_decode(
        dst: *mut i32,
        src: *const u8,
        n: usize,
        state: *mut u32,
        utf: bool,
    ) -> usize;
    fn __velc_stream_mb_encode(dst: *mut u8, wc: i32, utf: bool) -> usize;
}
verus! {
fn choose_orientation(old:i8,requested:i32,utf:bool)->(r:i8)
    requires -1<=old<=2
    ensures -1<=r<=2,old!=0 || requested==0 ==> r==old,
        old==0 && requested!=0 ==> r==if requested<0{-1i8}else if utf{2i8}else{1i8}
{if old!=0||requested==0{old}else if requested<0{-1}else if utf{2}else{1}}
fn public_orientation(raw:i8)->(r:i32)
    ensures r==if raw<0{-1i32}else if raw>0{1i32}else{0i32}
{if raw<0{-1}else if raw>0{1}else{0}}
fn push_room(used:usize,n:usize)->(r:Option<usize>)
    ensures r.is_some()==(used as int+n<=8),
            r.is_some() ==> r.unwrap()==used+n && r.unwrap()<=8
{if used>8||n>8-used{None}else{Some(used+n)}}
fn encode_count(n:usize)->(r:bool)
    ensures r==(1<=n<=4)
{1<=n&&n<=4}
fn read_failure(partial:bool,read_byte:bool)->(r:(bool,bool))
    ensures r.0==partial,r.1==(partial&&read_byte)
{(partial,partial&&read_byte)}
fn decoder_width(code:usize,window:usize)->(r:Option<usize>)
    ensures r.is_some()==(window>0 && code<=4 && code<=window),
        r.is_some() ==> 1<=r.unwrap()<=window && r.unwrap()==if code==0{1usize}else{code}
{if window==0||code>4||code>window{None}else if code==0{Some(1)}else{Some(code)}}
fn consumed_cache(pushed:usize,n:usize)->(r:(usize,usize))
    ensures r.0<=pushed,r.1<=n,r.0+n==pushed+r.1,
       r.1==if n>pushed{n-pushed}else{0}
{if n<=pushed{(pushed-n,0)}else{(0,n-pushed)}}
// The caller owns the FILE lock and supplies the live buffer cursors.
// This only checks the value projection, not the validity of raw storage.
#[inline(always)]
fn cache_window(pushed:usize,at:usize,end:usize)->(r:(usize,usize,usize))
    requires at<=end
    ensures
        r.0==if pushed<=4 {pushed}else{4usize},
        r.1==if end-at<=4-r.0 {end-at}else{4-r.0},
        r.2==r.0+r.1,
        r.0<=pushed && r.1<=end-at && r.2<=4,
{
    let prefix=pushed.min(4);
    let raw=(end-at).min(4-prefix);
    (prefix,raw,prefix+raw)
}
#[inline(always)]
fn cache_commit(code:usize,window:usize,pushed:usize,at:usize,_end:usize)
    ->(r:Option<(usize,usize)>)
    requires at<=_end, window<=4, window as int<=pushed as int+(_end-at)
    ensures
        r.is_some()==(window>0 && code<=4 && code<=window),
        r.is_some() ==> {
            let width=if code==0 {1usize}else{code};
            let consumed=if width<=pushed {pushed-width}else{0};
            let raw=if width<=pushed {0}else{width-pushed};
            let (left,next)=r.unwrap();
            left==consumed && next as int==at as int+raw && at<=next<=_end
        },
{
    let width=decoder_width(code,window)?;
    let (left,raw)=consumed_cache(pushed,width);
    Some((left,at+raw))
}
#[inline(always)]
fn wide_line_last(n:i32)->(last:usize)
    requires n>0
    ensures last as int+1==n
{(n-1) as usize}
#[inline(always)]
fn wide_line_step(i:usize,last:usize)->(next:Option<usize>)
    ensures next.is_some()==(i<last),
        next.is_some() ==> i<last && next.unwrap()==i+1 && next.unwrap()<=last
{if i<last{Some(i+1)}else{None}}
#[inline(always)]
fn chunk_room(used:usize,n:usize,cap:usize)->(r:Option<usize>)
    ensures
        r.is_some()==(used as int+n<=cap),
        r.is_some() ==> used<=r.unwrap()<=cap && r.unwrap()==used as int+n,
        r.is_some() && n>0 ==> r.unwrap()>used,
{
    if used>cap||n>cap-used {None} else {Some(used+n)}
}
}
impl File {
    pub(super) fn orient(&self, mode: i32) -> i8 {
        let old = self.orientation.load(Ordering::Relaxed);
        let utf = old == 0 && mode > 0 && unsafe { __ctype_get_mb_cur_max() } > 1;
        let new = choose_orientation(old, mode, utf);
        if old != new {
            self.orientation.store(new, Ordering::Relaxed);
        }
        new
    }
}
fn coding(f: &File) -> Option<bool> {
    let mode = f.orient(1);
    if mode <= 0 {
        fail(EINVAL, None)
    } else {
        Some(mode == 2)
    }
}
pub(super) fn wide_access(f: &File, needed: u8) -> bool {
    // Pinned __toread/__towrite reject a FILE's declared access before a
    // syscall and set ferror without replacing errno.
    if f.access.load(Ordering::Relaxed) & needed == 0 {
        f.error.store(true, Ordering::Relaxed);
        false
    } else {
        f.accepts_access(needed)
    }
}
fn encoded(wc: i32, utf: bool) -> Option<([u8; 4], usize)> {
    let mut bytes = [0; 4];
    let n = unsafe { __velc_stream_mb_encode(bytes.as_mut_ptr(), wc, utf) };
    encode_count(n).then_some((bytes, n))
}
fn push_bytes(f: &File, bytes: &[u8]) -> bool {
    if !begin_pushback(f) {
        return false;
    }
    let (b, used) = unsafe { &mut *f.pushback.get() };
    let Some(new) = push_room(*used, bytes.len()) else {
        return false;
    };
    let Some(dst) = b.get_mut(UNGET - new..UNGET - *used) else {
        return false;
    };
    for (out, &c) in dst.iter_mut().zip(bytes.iter()) {
        *out = c;
    }
    *used = new;
    f.started.store(true, Ordering::Relaxed);
    f.eof.store(false, Ordering::Relaxed);
    true
}
fn read_cache(f: &File, utf: bool) -> Option<i32> {
    let (back, used) = unsafe { &mut *f.pushback.get() };
    let b = unsafe { &mut *f.buffer.get() };
    if b.used != 0 {
        return None;
    }
    let mut buf = [0u8; 4];
    let (prefix, raw_count, n) = cache_window(*used, b.read_at, b.read_end);
    for (dst, src) in buf
        .iter_mut()
        .zip(back.get(UNGET - *used..)?.iter())
        .take(prefix)
    {
        *dst = *src;
    }
    if raw_count != 0 {
        unsafe {
            ptr::copy_nonoverlapping(
                b.data.add(b.read_at),
                buf.as_mut_ptr().add(prefix),
                raw_count,
            )
        };
    }
    if n == 0 {
        return None;
    }
    let (mut wc, mut state) = (0, 0);
    let status = unsafe { __velc_stream_mb_decode(&mut wc, buf.as_ptr(), n, &mut state, utf) };
    if status == DEC_MORE {
        // The pinned buffered mbtowc trial sets EILSEQ for an incomplete
        // window; a successful bytewise continuation does not clear errno.
        errno(EILSEQ);
    }
    let (left, next) = cache_commit(status, n, *used, b.read_at, b.read_end)?;
    *used = left;
    b.read_at = next;
    Some(wc)
}
fn get(f: &File, utf: bool) -> u32 {
    if !wide_access(f, RD) {
        return WEOF;
    }
    if let Some(wc) = read_cache(f, utf) {
        return wc as u32;
    }
    let (mut state, mut wc) = (0, 0);
    loop {
        let byte = one_input(f);
        if byte < 0 {
            if read_failure(state != 0, false).0 {
                f.error.store(true, Ordering::Relaxed);
                errno(EILSEQ);
            }
            return WEOF;
        }
        let b = byte as u8;
        let partial = state != 0;
        match unsafe { __velc_stream_mb_decode(&mut wc, &b, 1, &mut state, utf) } {
            DEC_MORE => {}
            DEC_BAD => {
                let (mark, put_back) = read_failure(partial, true);
                if mark {
                    f.error.store(true, Ordering::Relaxed);
                }
                if put_back {
                    push_bytes(f, &[b]);
                }
                return WEOF;
            }
            _ => return wc as u32,
        }
    }
}
fn put(f: &File, wc: i32, utf: bool) -> u32 {
    let Some((bytes, n)) = encoded(wc, utf) else {
        f.error.store(true, Ordering::Relaxed);
        return WEOF;
    };
    if wide_access(f, WR) && output(f, bytes.as_ptr(), n) == n {
        wc as u32
    } else {
        f.error.store(true, Ordering::Relaxed);
        WEOF
    }
}
// The formatted wide sink holds the FILE lock for this entire session.
// Permission is checked at actual output, not when formatting an empty string.
pub(crate) struct FormattedSession<'a> {
    pub(crate) file: &'a File,
    previous_error: bool,
}
impl FormattedSession<'_> {
    pub(crate) fn failed(&self) -> bool {
        self.file.error.load(Ordering::Relaxed)
    }
}
impl Drop for FormattedSession<'_> {
    #[inline(always)]
    fn drop(&mut self) {
        if self.previous_error {
            self.file.error.store(true, Ordering::Relaxed);
        }
    }
}
pub(crate) unsafe fn formatted_session<'a>(p: *const c_void) -> Option<FormattedSession<'a>> {
    let f = unsafe { file(p) }.or_else(|| fail(EBADF, None))?;
    coding(f)?;
    Some(FormattedSession {
        file: f,
        previous_error: f.error.swap(false, Ordering::Relaxed),
    })
}
pub(crate) fn formatted_writable(f: &File) -> bool {
    wide_access(f, WR)
}
pub(crate) fn formatted_utf(f: &File) -> bool {
    f.orientation.load(Ordering::Relaxed) == 2
}
pub(crate) fn formatted_scalar(f: &File, c: i32) -> bool {
    put(f, c, formatted_utf(f)) != WEOF
}
/// # Safety
/// A live FILE. Ordinary orientation holds its reentrant lock.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fwide(p: *const c_void, mode: i32) -> i32 {
    let _g = unsafe { stream_guard(p) };
    unsafe { file(p) }.map_or(0, |f| public_orientation(f.orient(mode)))
}
/// # Safety
/// Live FILE, caller serializes this unlocked operation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __fgetwc_unlocked(p: *const c_void) -> u32 {
    let Some(f) = (unsafe { file(p) }) else {
        return fail(EBADF, WEOF);
    };
    coding(f).map_or(WEOF, |utf| get(f, utf))
}
/// # Safety
/// Live FILE, caller serializes this unlocked operation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __fputwc_unlocked(wc: i32, p: *const c_void) -> u32 {
    let Some(f) = (unsafe { file(p) }) else {
        return fail(EBADF, WEOF);
    };
    coding(f).map_or(WEOF, |utf| put(f, wc, utf))
}
/// # Safety
/// Live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetwc(p: *const c_void) -> u32 {
    let _g = unsafe { stream_guard(p) };
    unsafe { __fgetwc_unlocked(p) }
}
/// # Safety
/// Live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputwc(wc: i32, p: *const c_void) -> u32 {
    let _g = unsafe { stream_guard(p) };
    unsafe { __fputwc_unlocked(wc, p) }
}
/// # Safety
/// Live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getwc(p: *const c_void) -> u32 {
    unsafe { fgetwc(p) }
}
/// # Safety
/// Live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn putwc(wc: i32, p: *const c_void) -> u32 {
    unsafe { fputwc(wc, p) }
}
#[unsafe(no_mangle)]
pub extern "C" fn getwchar() -> u32 {
    unsafe { fgetwc(ptr::from_ref(&INPUT).cast()) }
}
#[unsafe(no_mangle)]
pub extern "C" fn putwchar(wc: i32) -> u32 {
    unsafe { fputwc(wc, ptr::from_ref(&OUTPUT).cast()) }
}
/// # Safety
/// Live, readable FILE. Pushback either commits a complete character or none.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ungetwc(wc: u32, p: *const c_void) -> u32 {
    let _g = unsafe { stream_guard(p) };
    let Some(f) = (unsafe { file(p) }) else {
        return fail(EBADF, WEOF);
    };
    let Some(utf) = coding(f) else {
        return WEOF;
    };
    if wc == WEOF || !wide_access(f, RD) || !drain_output(f) {
        return WEOF;
    }
    let Some((bytes, n)) = encoded(wc as i32, utf) else {
        return WEOF;
    };
    if bytes.get(..n).is_some_and(|b| push_bytes(f, b)) {
        wc
    } else {
        WEOF
    }
}
/// # Safety
/// Live FILE and writable destination of n wide units, if n is positive.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetws(dst: *mut i32, n: i32, p: *const c_void) -> *mut i32 {
    if n == 0 {
        return dst;
    }
    if n < 0 {
        return fail(EINVAL, ptr::null_mut());
    }
    let _g = unsafe { stream_guard(p) };
    let Some(f) = (unsafe { file(p) }) else {
        return fail(EBADF, ptr::null_mut());
    };
    let last = wide_line_last(n);
    let mut i = 0;
    if n > 1 {
        let Some(utf) = coding(f) else {
            return ptr::null_mut();
        };
        while let Some(next) = wide_line_step(i, last) {
            let wc = get(f, utf);
            if wc == WEOF {
                break;
            }
            unsafe {
                dst.add(i).write(wc as i32);
            }
            i = next;
            if wc == 10 {
                break;
            }
        }
    }
    // i starts at zero and only advances to a checked index <= last.
    unsafe {
        dst.add(i).write(0);
    }
    if i == 0 || f.error.load(Ordering::Relaxed) {
        ptr::null_mut()
    } else {
        dst
    }
}
/// # Safety
/// Live FILE and stable, NUL-terminated wide string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputws(mut s: *const i32, p: *const c_void) -> i32 {
    let _g = unsafe { stream_guard(p) };
    let Some(f) = (unsafe { file(p) }) else {
        return fail(EBADF, -1);
    };
    let Some(utf) = coding(f) else {
        return -1;
    };
    let mut bytes = [0; BUFSIZ];
    loop {
        let mut used = 0;
        let mut end = false;
        while used < bytes.len() {
            let wc = unsafe { s.read() };
            if wc == 0 {
                end = true;
                break;
            }
            let Some((char_bytes, n)) = encoded(wc, utf) else {
                return -1;
            };
            let Some(next) = chunk_room(used, n, bytes.len()) else {
                break;
            };
            let Some(d) = bytes.get_mut(used..next) else {
                return fail(EIO, -1);
            };
            let Some(a) = char_bytes.get(..n) else {
                return fail(EIO, -1);
            };
            d.copy_from_slice(a);
            used = next;
            s = unsafe { s.add(1) };
        }
        if used != 0 && (!wide_access(f, WR) || output(f, bytes.as_ptr(), used) != used) {
            return -1;
        }
        if end {
            // musl returns the final conversion chunk length (including the
            // zero-length chunk when the encoded string ends at BUFSIZ).
            return used as i32;
        }
    }
}
core::arch::global_asm!(
    ".weak fgetwc_unlocked,getwc_unlocked,fputwc_unlocked,putwc_unlocked",
    ".set fgetwc_unlocked,__fgetwc_unlocked",
    ".set getwc_unlocked,__fgetwc_unlocked",
    ".set fputwc_unlocked,__fputwc_unlocked",
    ".set putwc_unlocked,__fputwc_unlocked",
    ".weak getwchar_unlocked,putwchar_unlocked,fgetws_unlocked,fputws_unlocked",
    ".set getwchar_unlocked,getwchar",
    ".set putwchar_unlocked,putwchar",
    ".set fgetws_unlocked,fgetws",
    ".set fputws_unlocked,fputws",
);
