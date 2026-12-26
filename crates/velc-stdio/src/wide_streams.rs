//! Wide characters on streams, in the encoding that the first fwide fixed.
#![allow(clippy::manual_range_contains)]
use super::*;
use vstd::prelude::*;
const WEOF: u32 = u32::MAX;
const EILSEQ: i32 = 84;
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
/// Bytes of the character that a decoder found in a window. Zero stands for
/// the null character, and other codes for none.
fn decoder_width(code:usize,window:usize)->(r:Option<usize>)
    ensures r.is_some()==(window>0 && code<=4 && code<=window),
        r.is_some() ==> 1<=r.unwrap()<=window && r.unwrap()==if code==0{1usize}else{code}
{if window==0||code>4||code>window{None}else if code==0{Some(1)}else{Some(code)}}
fn encode_count(n:usize)->(r:bool)
    ensures r==(1<=n<=4)
{1<=n&&n<=4}
fn chunk_room(used:usize,n:usize,cap:usize)->(r:Option<usize>)
    ensures
        r.is_some()==(used as int+n<=cap),
        r.is_some() ==> used<=r.unwrap()<=cap && r.unwrap()==used as int+n,
{
    if used>cap||n>cap-used {None} else {Some(used+n)}
}
fn wide_line_last(n:i32)->(last:usize)
    requires n>0
    ensures last as int+1==n
{(n-1) as usize}
}
impl File {
    pub(super) fn orient(&self, mode: i32) -> i32 {
        if mode != 0 && self.encoding.get() == Encoding::Undecided {
            let utf = unsafe { __ctype_get_mb_cur_max() } > 1;
            self.encoding
                .set(if utf { Encoding::Utf8 } else { Encoding::Bytes });
        }
        self.mode.set(choose_orientation(self.mode.get(), mode));
        self.mode.get()
    }
    fn utf(&self) -> bool {
        self.encoding.get() == Encoding::Utf8
    }
}
fn encoded(wc: i32, utf: bool) -> Option<([u8; 4], usize)> {
    let mut text = [0; 4];
    let n = unsafe { __velc_stream_mb_encode(text.as_mut_ptr(), wc, utf) };
    encode_count(n).then_some((text, n))
}
pub(super) enum Decoded {
    Bad,
    More,
    Char(i32),
}
pub(super) fn decode_byte(f: &File, b: u8, state: &mut u32) -> Decoded {
    let mut wc = 0;
    match unsafe { __velc_stream_mb_decode(&raw mut wc, &raw const b, 1, state, f.utf()) } {
        0 | 1 => Decoded::Char(wc),
        n if n == usize::MAX - 1 => Decoded::More,
        _ => Decoded::Bad,
    }
}
fn get(f: &File) -> u32 {
    f.orient(1);
    // SAFETY: the window is not used when `skip` changes it.
    let window = unsafe { f.buffer() }.peek();
    let n = window.len().min(4);
    if n != 0 {
        let (mut wc, mut state) = (0, 0);
        let code = unsafe {
            __velc_stream_mb_decode(&raw mut wc, window.as_ptr(), n, &raw mut state, f.utf())
        };
        if let Some(width) = decoder_width(code, n) {
            f.skip(width);
            return wc as u32;
        }
        // An incomplete character counts as invalid here, although its rest
        // may follow.
        errno(EILSEQ);
    }
    let (mut state, mut first) = (0, true);
    loop {
        let c = get_byte(f);
        if c < 0 {
            if !first {
                f.raise(F_ERR);
                errno(EILSEQ);
            }
            return WEOF;
        }
        match decode_byte(f, c as u8, &mut state) {
            Decoded::Char(wc) => return wc as u32,
            Decoded::More => first = false,
            Decoded::Bad => {
                if !first {
                    f.raise(F_ERR);
                    push_back(f, &[c as u8]);
                }
                return WEOF;
            }
        }
    }
}
pub(crate) fn put(f: &File, wc: i32) -> u32 {
    f.orient(1);
    let good = if (0..128).contains(&wc) {
        put_byte(f, wc as u8) >= 0
    } else {
        encoded(wc, f.utf()).is_some_and(|(text, n)| output(f, text.as_ptr(), n) >= n)
    };
    if good {
        return wc as u32;
    }
    f.raise(F_ERR);
    WEOF
}
/// Encode as much of a wide string as fits in `room` bytes, like wcsrtombs, and
/// give it to `keep`: the source becomes null when its end is read, not when
/// the text before it fills the room. None if a character has no encoding.
pub(super) fn encode_piece(
    src: &mut *const i32,
    room: usize,
    encoding: Encoding,
    mut keep: impl FnMut(&[u8]),
) -> Option<usize> {
    let mut used = 0;
    loop {
        if used == room {
            return Some(used);
        }
        let wc = unsafe { src.read() };
        if wc == 0 {
            *src = ptr::null();
            return Some(used);
        }
        let (text, n) = encoded(wc, encoding == Encoding::Utf8)?;
        let Some(next) = chunk_room(used, n, room) else {
            return Some(used);
        };
        keep(text.get(..n)?);
        used = next;
        *src = src.wrapping_add(1);
    }
}
/// Formatted wide output, which reports only its own errors.
pub(crate) fn formatted_wide(f: &File, run: impl FnOnce() -> i32) -> i32 {
    f.orient(1);
    let earlier = f.flags.get() & F_ERR;
    f.clear(F_ERR);
    let r = run();
    let r = if f.failed() { -1 } else { r };
    f.raise(earlier);
    r
}
/// # Safety
/// A live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fwide(p: *const c_void, mode: i32) -> i32 {
    let (f, _guard) = unsafe { locked(p) };
    f.orient(mode)
}
/// # Safety
/// A live FILE that no other thread uses.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __fgetwc_unlocked(p: *const c_void) -> u32 {
    get(unsafe { file(p) })
}
/// # Safety
/// A live FILE that no other thread uses.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __fputwc_unlocked(wc: i32, p: *const c_void) -> u32 {
    put(unsafe { file(p) }, wc)
}
/// # Safety
/// A live FILE.
// Not inlined, or LLVM would give it and the function that only calls it one
// address.
#[inline(never)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetwc(p: *const c_void) -> u32 {
    let (f, _guard) = unsafe { locked(p) };
    get(f)
}
/// # Safety
/// A live FILE.
// Not inlined, or LLVM would give it and the function that only calls it one
// address.
#[inline(never)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputwc(wc: i32, p: *const c_void) -> u32 {
    let (f, _guard) = unsafe { locked(p) };
    put(f, wc)
}
/// # Safety
/// A live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getwc(p: *const c_void) -> u32 {
    unsafe { fgetwc(p) }
}
/// # Safety
/// A live FILE.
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
/// A live FILE.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ungetwc(wc: u32, p: *const c_void) -> u32 {
    let (f, _guard) = unsafe { locked(p) };
    f.orient(1);
    if !f.reads() {
        to_read(f);
    }
    if !f.reads() || wc == WEOF {
        return WEOF;
    }
    let text = encoded(wc as i32, f.utf());
    let pushed = text
        .as_ref()
        .and_then(|(text, n)| text.get(..*n))
        .is_some_and(|text| push_back(f, text));
    if pushed { wc } else { WEOF }
}
/// # Safety
/// A live FILE and a writable destination of n wide characters.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fgetws(dst: *mut i32, n: i32, p: *const c_void) -> *mut i32 {
    if n == 0 {
        return dst;
    }
    if n < 0 {
        return fail(EINVAL, ptr::null_mut());
    }
    let (f, _guard) = unsafe { locked(p) };
    let mut used = 0;
    while used < wide_line_last(n) {
        let wc = get(f);
        if wc == WEOF {
            break;
        }
        unsafe { dst.add(used).write(wc as i32) };
        used += 1;
        if wc == NEWLINE as u32 {
            break;
        }
    }
    unsafe { dst.add(used).write(0) };
    if used == 0 || f.failed() {
        ptr::null_mut()
    } else {
        dst
    }
}
/// The result is the length of the last piece that was written.
///
/// # Safety
/// A live FILE and a terminated wide string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fputws(mut s: *const i32, p: *const c_void) -> i32 {
    let (f, _guard) = unsafe { locked(p) };
    f.orient(1);
    let mut piece = [0; BUFSIZ];
    let mut n = 0;
    while !s.is_null() {
        let mut used = 0;
        let keep = |text: &[u8]| {
            for (to, from) in piece.iter_mut().skip(used).zip(text) {
                *to = *from;
            }
            used += text.len();
        };
        let Some(got) = encode_piece(&mut s, BUFSIZ, f.encoding.get(), keep) else {
            return -1;
        };
        n = got;
        if n == 0 {
            break;
        }
        if output(f, piece.as_ptr(), n) < n {
            return -1;
        }
    }
    n as i32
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
