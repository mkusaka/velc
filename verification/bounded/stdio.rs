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

// Diagnostic replay of the withdrawn trial in decision 0288.
#[kani::proof]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn stream_setup() {
    use core::mem::MaybeUninit;
    let (f, mut want, flags, mut metadata) = symbolic_file();
    let (mode, before, size, address, sample, old, backed): (i32, i32, usize, usize, u8, u8, bool) =
        kani::any();
    let pos = usize::from(sample % 34);
    let mut room = [MaybeUninit::<u8>::uninit(); 34];
    room[pos].write(old);
    let (buf, size) = if backed {
        (room.as_mut_ptr().wrapping_add(1).cast::<u8>(), size % 33)
    } else {
        (ptr::without_provenance_mut(address), size)
    };
    let valid = (0..=2).contains(&mode);
    let replace = (0..2).contains(&mode) && buf.addr() != 0 && size >= 8;
    kani::assume(!replace || buf.addr().checked_add(size).is_some());
    if replace {
        if want[0] == 0 && want[4] == 0 {
            want[2] = 0;
        }
        want[6] = buf.addr() + 8;
        kani::assert(
            crate::buffer::at(buf, 8).addr() == want[6],
            "setvbuf follows native pointer addition",
        );
        want[7] = size - 8;
    } else if mode == 2 {
        want[7] = 0;
    }
    metadata.cells[3] = if mode == 1 && want[7] != 0 {
        i32::from(b'\n')
    } else {
        -1
    };
    unsafe {
        calls::ERRNO = before;
        let result = super::super::setvbuf(
            (&raw const f).cast(),
            buf,
            mode,
            size,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Tracked::assume_new(),
        );
        assert!(result == if valid { 0 } else { -1 });
        assert!(room[pos].assume_init() == old);
    }
    let at = usize::from(kani::any::<u8>() & 7);
    let actual = crate::buffer::bounded_image::image(unsafe { f.buffer() });
    kani::assert(
        !backed || actual[6] == want[6],
        "setvbuf selects the real replacement backing",
    );
    kani::assert(
        backed || actual[6] == want[6],
        "setvbuf selects the address-only replacement backing",
    );
    kani::assert(actual[7] == want[7], "setvbuf selects the offered capacity");
    kani::assert(actual[2] == want[2], "setvbuf keeps the live read floor");
    kani::assert(
        actual[at] == want[at],
        "setvbuf keeps live windows and configures only the offered backing",
    );
    kani::assert(
        f.line_byte.get() == metadata.cells[3],
        "setvbuf applies line buffering to every live backend",
    );
    assert!(f.flags.get() == if valid { flags | 64 } else { flags });
    frame(&f, metadata, before);
}

#[derive(Clone, Copy)]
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

#[derive(Clone, Copy)]
struct PositionFrame {
    file: *mut File,
    replacement: *mut File,
    aliased_position: *mut i64,
    before: i32,
    after: i32,
    words: [usize; 8],
    flags: u32,
    metadata: Metadata,
    result: i64,
}

static mut POS_FRAME: Option<PositionFrame> = None;
static mut POS_CALL: Option<(usize, i64, i32, bool)> = None;

unsafe fn position_reply(p: *const c_void, off: i64, from: i32, seek: bool) -> i64 {
    unsafe {
        let previous = POS_CALL;
        POS_CALL = Some((p.addr(), off, from, seek));
        let f = POS_FRAME.unwrap();
        kani::assert(
            previous.is_none() && p.addr() == f.file.addr(),
            "stdio positioning forwards the live FILE once",
        );
        let file = &*f.file;
        let at = usize::from(kani::any::<u8>() & 7);
        assert!(
            crate::buffer::bounded_image::image(file.buffer())[at] == f.words[at]
                && file.flags.get() == f.flags
        );
        frame(file, f.metadata, f.before);
        // The delegate may install a different valid FILE image before returning.
        ptr::swap(f.file, f.replacement);
        if !f.aliased_position.is_null() {
            f.aliased_position.write(kani::any());
        }
        calls::ERRNO = f.after;
        f.result
    }
}

unsafe extern "C" fn position_seek(p: *const c_void, off: i64, from: i32) -> i32 {
    if unsafe { position_reply(p, off, from, true) } < 0 {
        -1
    } else {
        0
    }
}

unsafe extern "C" fn position_tell(p: *const c_void) -> i64 {
    unsafe { position_reply(p, 0, 0, false) }
}

// musl src/stdio/{fseek,ftell,fgetpos,fsetpos}.c at their shared C delegates.
#[kani::proof]
#[kani::stub(super::super::__fseeko, position_seek)]
#[kani::stub(super::super::__ftello, position_tell)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn positioning() {
    use super::super::{fgetpos, fseek, fsetpos, ftell};
    use core::mem::MaybeUninit;
    let (mut file, mut words, flags, metadata) = symbolic_file();
    let (mut next, expect, next_flags, next_meta) = symbolic_file();
    let (before, after, choice, offset, from, answer, overlap): (
        i32,
        i32,
        u8,
        i64,
        i32,
        i64,
        bool,
    ) = kani::any();
    let (position, tail, first, second, last, initialized): (i64, i64, i64, i64, i64, bool) =
        kani::any();
    let mut input = [position, tail];
    let mut output = [
        MaybeUninit::new(first),
        MaybeUninit::uninit(),
        MaybeUninit::new(second),
        MaybeUninit::new(last),
    ];
    if initialized {
        output[1].write(position);
    }
    let aliased = if choice & 3 == 3 && overlap {
        input.as_mut_ptr()
    } else {
        ptr::null_mut()
    };
    let p = &raw mut file;
    unsafe {
        if !aliased.is_null() {
            words[6] = aliased.addr();
            words[7] = 16;
            file.buffer
                .get()
                .write(crate::buffer::bounded_image::window(words));
        }
        calls::ERRNO = before;
        POS_FRAME = Some(PositionFrame {
            file: p.cast(),
            replacement: &raw mut next,
            aliased_position: aliased,
            before,
            after,
            words,
            flags,
            metadata,
            result: answer,
        });
        let status = if answer < 0 { -1 } else { 0 };
        let (expected_off, expected_from, seek) = match choice & 3 {
            0 => {
                assert!(fseek(p.cast(), offset, from) == status);
                (offset, from, true)
            }
            1 => {
                kani::assert(
                    ftell(p.cast()) == answer,
                    "ftell preserves the signed delegate result",
                );
                (0, 0, false)
            }
            2 => {
                assert!(fgetpos(p.cast(), output[1].as_mut_ptr()) == status);
                (0, 0, false)
            }
            _ => {
                assert!(fsetpos(p.cast(), input.as_ptr()) == status);
                (position, 0, true)
            }
        };
        let called = POS_CALL;
        kani::assert(
            called == Some((p.addr(), expected_off, expected_from, seek)),
            "stdio positioning forwards the requested offset and origin",
        );
        if choice & 3 == 2 && answer >= 0 {
            kani::assert(
                output[1].assume_init() == answer,
                "fgetpos writes only the returned position on success",
            );
        } else if initialized {
            kani::assert(
                output[1].assume_init() == position,
                "fgetpos writes only the returned position on success",
            );
        }
        assert!(
            output[0].assume_init() == first
                && output[2].assume_init() == second
                && output[3].assume_init() == last
        );
        assert!(input[1] == tail && (!aliased.is_null() || input[0] == position));
    }
    let at = usize::from(kani::any::<u8>() & 7);
    assert!(
        crate::buffer::bounded_image::image(unsafe { file.buffer() })[at] == expect[at]
            && file.flags.get() == next_flags
    );
    frame(&file, next_meta, after);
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
