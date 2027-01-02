//! Stdio's one-call adapters in musl src/stdio/{getw,putw,setbuf,setbuffer,setlinebuf,ext}.c.
use super::*;
#[path = "calls.rs"]
mod calls;

static mut WORD_CALL: Option<(usize, usize, usize, Option<i32>)> = None;
static mut WORD: i32 = 0;
static mut ITEMS: usize = 0;
static mut PREFIX: usize = 0;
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
        // musl fread divides the bytes transferred by the item size, even at EOF.
        let copied = if n == 0 { 0 } else { PREFIX.min(size) };
        if copied != 0 {
            let bytes = WORD.to_ne_bytes();
            ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast(), copied);
        }
        stream_errno();
        usize::from(size != 0 && copied == size)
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
    let (write, ok, count, word, before, effect): (bool, bool, u8, i32, i32, Option<i32>) =
        kani::any();
    let prefix = usize::from(count % 5);
    unsafe {
        ITEMS = usize::from(ok);
        PREFIX = prefix;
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
        if write {
            assert!(result == if ok { 0 } else { -1 });
        } else {
            kani::assert(
                result == if prefix == 4 { word } else { -1 },
                "getw returns EOF for a short item",
            );
        }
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

struct Metadata {
    lock: (u32, u64),
    cells: [i32; 4],
    encoding: Encoding,
    backend: &'static Backend,
    cookie: *mut c_void,
    next: *mut File,
    next_held: *const File,
    line: *mut u8,
}

// Model the addresses of all live cursors, without allocating a fixed byte window.
fn symbolic_file() -> (File, [usize; 8], u32, Metadata) {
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
    use calls::Argument;
    let (flags, cells, lock): (u32, [i32; 4], (u32, u64)) = kani::any();
    let encoding = match kani::any::<u8>() {
        0 => Encoding::Undecided,
        1 => Encoding::Bytes,
        _ => Encoding::Utf8,
    };
    // Every backend a live stream can have.
    let backend = match kani::any::<u8>() {
        0 => &DESCRIPTOR,
        1 => &FIRST_WRITE,
        2 => &cookie::COOKIE,
        3 => &memstream::FIXED,
        4 => &memstream::GROWING,
        5 => &memstream::WIDE,
        _ => &memstream::SOURCE,
    };
    let expected = Metadata {
        lock,
        cells,
        encoding,
        backend,
        cookie: Argument::free(),
        next: Argument::free(),
        next_held: Argument::free(),
        line: Argument::free(),
    };
    let f = File::new(cells[0], flags, backend, window(words));
    crate::stream_lock::bounded_frame::seed(&f.lock, lock);
    f.pipe_pid.set(cells[1]);
    f.mode.set(cells[2]);
    f.line_byte.set(cells[3]);
    f.encoding.set(encoding);
    f.cookie.set(expected.cookie);
    f.next.set(expected.next);
    f.next_held.set(expected.next_held);
    f.line.set(expected.line);
    (f, words, flags, expected)
}

fn frame(f: &File, expected: Metadata, before: i32) {
    // Flags and every buffer word are checked separately by each operation.
    let File {
        lock,
        flags: _,
        fd,
        pipe_pid,
        mode,
        encoding,
        line_byte,
        buffer: _,
        backend,
        cookie,
        next,
        next_held,
        line,
    } = f;
    kani::assert(
        crate::stream_lock::bounded_frame::image(lock) == expected.lock
            && [fd.get(), pipe_pid.get(), mode.get(), line_byte.get()] == expected.cells
            && encoding.get() == expected.encoding
            && ptr::eq(backend.get(), expected.backend)
            && cookie.get() == expected.cookie
            && next.get() == expected.next
            && next_held.get() == expected.next_held
            && line.get() == expected.line,
        "stdio metadata frame keeps every live FILE member",
    );
    assert!(unsafe { calls::ERRNO } == before);
}

static mut STATUS_ERRNO_LOOKUPS: usize = 0;

pub(crate) unsafe extern "C" fn status_errno() -> *mut i32 {
    unsafe { STATUS_ERRNO_LOOKUPS += 1 };
    calls::errno_pointer()
}

pub(crate) fn check_status_entries(tid: u32) -> bool {
    let (f, cursors, flags, mut metadata) = symbolic_file();
    let (op, raw, path, before): (u8, bool, u8, i32) = kani::any();
    let op = op % 4;
    let path = path % 3;
    let entered = !raw && path != 0;
    if entered {
        crate::stream_lock::end_elision();
        metadata.lock = if path == 1 {
            (0, 0)
        } else {
            let waiters = if kani::any() { 0x8000_0000 } else { 0 };
            (tid | waiters, metadata.lock.1.max(1))
        };
        crate::stream_lock::bounded_frame::seed(&f.lock, metadata.lock);
    }
    let p = ptr::from_ref(&f).cast();
    let fd = metadata.cells[0];
    let bad_fd = op == 3 && fd < 0;
    unsafe {
        STATUS_ERRNO_LOOKUPS = 0;
        calls::ERRNO = before;
        let r = match (op, raw) {
            (0, false) => feof(p),
            (0, true) => __velc_raw_feof(p),
            (1, false) => ferror(p),
            (1, true) => __velc_raw_ferror(p),
            (2, false) => {
                clearerr(p);
                0
            }
            (2, true) => {
                __velc_raw_clearerr(p);
                0
            }
            (_, false) => fileno(p),
            (_, true) => __velc_raw_fileno(p),
        };
        let expected_result = match op {
            0 => i32::from(flags & F_EOF != 0),
            1 => i32::from(flags & F_ERR != 0),
            2 => 0,
            _ if bad_fd => -1,
            _ => fd,
        };
        let expected_flags = if op == 2 {
            flags & !(F_EOF | F_ERR)
        } else {
            flags
        };
        kani::assert(
            r == expected_result,
            "stdio status returns the observed flag or descriptor",
        );
        kani::assert(
            f.flags.get() == expected_flags,
            "stdio status preserves all other flag bits",
        );
        kani::assert(
            STATUS_ERRNO_LOOKUPS == usize::from(bad_fd),
            "stdio status accesses errno only on descriptor failure",
        );
        let i = usize::from(kani::any::<u8>() & 7);
        kani::assert(
            crate::buffer::bounded_image::image(f.buffer())[i] == cursors[i],
            "stdio status preserves every cursor and backing word",
        );
        kani::assert(
            calls::ERRNO == if bad_fd { EBADF } else { before },
            "stdio status records EBADF on descriptor failure and otherwise preserves errno",
        );
    }
    frame(&f, metadata, if bad_fd { EBADF } else { before });
    entered
}

#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn unread_window() {
    use core::mem::MaybeUninit;
    let (f, words, flags, cells) = symbolic_file();
    let (before, a, b, old, initialized): (i32, usize, usize, usize, bool) = kani::any();
    let unread = words[1] - words[0];
    let mut out = [
        MaybeUninit::new(a),
        if unread == 0 && initialized {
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
            assert!(p.is_null());
            if initialized {
                assert!(out[1].assume_init() == old);
            }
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
