//! Stdio's one-call adapters in musl src/stdio/{getw,putw,setbuf,setbuffer,setlinebuf,ext}.c.
use super::*;
#[path = "calls.rs"]
mod calls;

static mut WORD_CALL: Option<(usize, usize, usize, Option<i32>)> = None;
static mut WORD: i32 = 0;
static mut ITEMS: usize = 0;
static mut BEFORE: i32 = 0;
static mut ERRNO_EFFECT: Option<i32> = None;

fn stream_errno() {
    unsafe {
        assert!(calls::ERRNO == BEFORE);
        // User stream callbacks can change errno even when they succeed.
        if let Some(errno) = ERRNO_EFFECT {
            calls::ERRNO = errno;
        }
    }
}

unsafe extern "C" fn read_word(
    p: *mut c_void,
    size: usize,
    n: usize,
    file: *const c_void,
) -> usize {
    unsafe {
        let old = WORD_CALL;
        assert!(old.is_none());
        WORD_CALL = Some((file.addr(), size, n, None));
        if ITEMS != 0 {
            p.cast::<i32>().write(WORD);
        }
        stream_errno();
        ITEMS
    }
}

unsafe extern "C" fn write_word(
    p: *const c_void,
    size: usize,
    n: usize,
    file: *const c_void,
) -> usize {
    unsafe {
        let old = WORD_CALL;
        assert!(old.is_none());
        WORD_CALL = Some((file.addr(), size, n, Some(p.cast::<i32>().read())));
        stream_errno();
        ITEMS
    }
}

#[kani::proof]
#[kani::stub(super::super::fread, read_word)]
#[kani::stub(super::super::fwrite, write_word)]
#[kani::stub(super::super::__errno_location, calls::errno)]
fn native_words() {
    use calls::Argument;
    let file: *const c_void = Argument::free();
    let (write, ok, word, before, effect): (bool, bool, i32, i32, Option<i32>) = kani::any();
    unsafe {
        ITEMS = usize::from(ok);
        WORD = word;
        calls::ERRNO = before;
        BEFORE = before;
        ERRNO_EFFECT = effect;
        let result = if write { putw(word, file) } else { getw(file) };
        let called = WORD_CALL;
        kani::assert(
            called == Some((file.addr(), 4, 1, write.then_some(word))),
            "stdio native words forward one int and the stream",
        );
        assert!(
            result
                == if !ok {
                    -1
                } else if write {
                    0
                } else {
                    word
                }
        );
        assert!(calls::ERRNO == effect.unwrap_or(before));
    }
}

static mut BUFFER_CALL: Option<(usize, usize, i32, usize)> = None;

#[allow(improper_ctypes_definitions)]
unsafe extern "C" fn configure(
    file: *const u8,
    buf: *mut u8,
    mode: i32,
    len: usize,
    _: Tracked<&mut PointsTo<u32>>,
    _: Tracked<&mut PointsTo<i32>>,
    _: Tracked<&mut PointsTo<Buffer>>,
) -> i32 {
    unsafe {
        let old = BUFFER_CALL;
        assert!(old.is_none());
        BUFFER_CALL = Some((file.addr(), buf.addr(), mode, len));
        assert!(calls::ERRNO == BEFORE);
    }
    if kani::any() { 0 } else { -1 }
}

#[kani::proof]
#[kani::stub(super::super::setvbuf, configure)]
#[kani::stub(super::super::__errno_location, calls::errno)]
fn buffer_config() {
    use calls::Argument;
    let file: *const u8 = Argument::free();
    let buf: *mut u8 = if kani::any() {
        ptr::null_mut()
    } else {
        Argument::free()
    };
    let (len, before): (usize, i32) = kani::any();
    unsafe {
        calls::ERRNO = before;
        BEFORE = before;
        let (addr, mode, size) = match kani::any::<u8>() {
            0 => {
                setbuf(
                    file,
                    buf,
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                );
                (buf.addr(), if buf.is_null() { 2 } else { 0 }, 1024)
            }
            1 => {
                setbuffer(
                    file,
                    buf,
                    len,
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                );
                (buf.addr(), if buf.is_null() { 2 } else { 0 }, len)
            }
            _ => {
                setlinebuf(
                    file,
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                );
                (0, 1, 0)
            }
        };
        let called = BUFFER_CALL;
        kani::assert(
            called == Some((file.addr(), addr, mode, size)),
            "stdio buffer helpers forward the native mode and extent",
        );
        kani::assert(
            calls::ERRNO == before,
            "stdio buffer helpers preserve errno",
        );
    }
}

// Model the addresses of all live cursors, without allocating a fixed byte window.
fn symbolic_file() -> (File, [usize; 8], u32, [i32; 4]) {
    use crate::buffer::bounded_image::window;
    let words: [usize; 8] = kani::any();
    let [rpos, rend, floor, wpos, wbase, wend, buf, cap] = words;
    kani::assume(if rpos == 0 {
        rend == 0
    } else {
        floor != 0 && floor <= rpos && rpos <= rend
    });
    kani::assume(if wbase == 0 {
        wpos == 0 && wend == 0
    } else {
        wbase <= wpos && wpos <= wend
    });
    kani::assume((rpos == 0 || wbase == 0) && buf > 8 && buf.checked_add(cap).is_some());
    let (flags, cells): (u32, [i32; 4]) = kani::any();
    let f = File::new(cells[0], flags, &DESCRIPTOR, window(words));
    f.pipe_pid.set(cells[1]);
    f.mode.set(cells[2]);
    f.line_byte.set(cells[3]);
    (f, words, flags, cells)
}

fn frame(f: &File, cells: [i32; 4], before: i32) {
    let at = usize::from(kani::any::<u8>() & 3);
    assert!(
        [
            f.fd.get(),
            f.pipe_pid.get(),
            f.mode.get(),
            f.line_byte.get()
        ][at]
            == cells[at]
    );
    assert!(unsafe { calls::ERRNO } == before);
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn unread_window() {
    use core::mem::MaybeUninit;
    let (f, words, flags, cells) = symbolic_file();
    let (before, a, b, old): (i32, usize, usize, usize) = kani::any();
    let unread = words[1] - words[0];
    let mut out = [
        MaybeUninit::new(a),
        if unread == 0 {
            MaybeUninit::new(old)
        } else {
            MaybeUninit::uninit()
        },
        MaybeUninit::new(b),
    ];
    let supplied = unread != 0 || kani::any();
    unsafe {
        calls::ERRNO = before;
        let size = if supplied {
            out[1].as_mut_ptr()
        } else {
            calls::Argument::free()
        };
        let p = __freadptr(
            (&raw const f).cast(),
            size,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Tracked::assume_new(),
        );
        if unread == 0 {
            assert!(p.is_null() && out[1].assume_init() == old);
        } else {
            kani::assert(
                p.addr() == words[0] && out[1].assume_init() == unread,
                "__freadptr returns exactly the unread window",
            );
        }
        assert!(out[0].assume_init() == a && out[2].assume_init() == b);
        let at = usize::from(kani::any::<u8>() & 7);
        assert!(
            crate::buffer::bounded_image::image(f.buffer())[at] == words[at]
                && f.flags.get() == flags
        );
    }
    frame(&f, cells, before);
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn discard_windows() {
    let (f, words, flags, cells) = symbolic_file();
    let before: i32 = kani::any();
    let mut want = words;
    want[0] = 0;
    want[1] = 0;
    want[3] = 0;
    want[4] = 0;
    want[5] = 0;
    unsafe {
        calls::ERRNO = before;
        let status = __fpurge((&raw const f).cast(), Tracked::assume_new());
        let at = usize::from(kani::any::<u8>() & 7);
        kani::assert(
            status == 0 && crate::buffer::bounded_image::image(f.buffer())[at] == want[at],
            "__fpurge discards both cursor windows and keeps the buffer",
        );
    }
    assert!(f.flags.get() == flags);
    frame(&f, cells, before);
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn set_error_bit() {
    let (f, words, flags, cells) = symbolic_file();
    let before: i32 = kani::any();
    unsafe {
        calls::ERRNO = before;
        __fseterr((&raw const f).cast(), Tracked::assume_new());
        kani::assert(
            f.flags.get() == (flags | 32),
            "__fseterr changes only the error bit",
        );
        let at = usize::from(kani::any::<u8>() & 7);
        assert!(crate::buffer::bounded_image::image(f.buffer())[at] == words[at]);
    }
    frame(&f, cells, before);
}

static mut FLUSH: Option<usize> = None;

unsafe extern "C" fn flush_model(file: *const c_void) -> i32 {
    unsafe {
        let old = FLUSH;
        assert!(old.is_none());
        FLUSH = Some(file.addr());
    }
    stream_errno();
    if kani::any() { 0 } else { -1 }
}

#[kani::proof]
#[kani::stub(super::super::fflush, flush_model)]
#[kani::stub(super::super::__errno_location, calls::errno)]
fn flush_all() {
    let (before, effect): (i32, Option<i32>) = kani::any();
    unsafe {
        calls::ERRNO = before;
        BEFORE = before;
        ERRNO_EFFECT = effect;
        _flushlbf();
        let called = FLUSH;
        kani::assert(called == Some(0), "_flushlbf forwards NULL to fflush");
        assert!(calls::ERRNO == effect.unwrap_or(before));
    }
}
