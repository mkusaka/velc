//! Streams over memory: a fixed area, a growing string of bytes or of wide
//! characters, and the wide string that swscanf reads.
use super::*;
use vstd::prelude::*;
const LIMIT: usize = isize::MAX as usize;
const O_CREAT: i32 = 0o100;
const WIDE_LIMIT: usize = LIMIT / 4;

verus! {
/// Position after a seek, which may not leave `0..=cap`.
fn position(pos:usize,len:usize,cap:usize,offset:i64,origin:i32)->(r:Option<usize>)
 requires pos<=i64::MAX,len<=i64::MAX,cap<=i64::MAX
 ensures r.is_some()==(0<=origin<=2 &&
     0 <= (if origin==0 {0} else if origin==1 {pos as int} else {len as int})+offset <=cap),
     r.is_some() ==> r.unwrap() as int==(if origin==0 {0} else if origin==1 {pos as int} else {len as int})+offset
{
 let base=if origin==0 {0} else if origin==1 {pos} else if origin==2 {len} else {return None;};
 let target=base as i128+offset as i128;
 if target<0||target>cap as i128{None}else{Some(target as usize)}
}
fn available(pos:usize,end:usize,want:usize)->(r:usize)
 ensures r<=want,r==if pos>=end{0}else if end-pos<want{end-pos}else{want as int},
    r>0 ==> pos as int+r<=end
{ if pos>=end{0}else if end-pos<want{end-pos}else{want} }
/// Size of the storage of a growing stream once `n` more elements and a
/// terminator are in it. None if that exceeds `limit`.
fn storage(old:u64,pos:u64,n:u64,limit:u64)->(r:Option<u64>)
 requires old<=limit<=i64::MAX
 ensures r.is_some() ==> pos as int+n<r.unwrap()<=limit && old<=r.unwrap(),
   pos as int+n<old ==> r==Some(old),
   pos as int+n>=limit ==> r.is_none()
{
 if n>=limit || pos>=limit-n {return None;}
 let end=pos+n;
 if end<old {return Some(old);}
 let (a,b)=(2*old+1,end+1);
 let r=a|b;
 assert(r>=a && r>=b) by(bit_vector) requires r==a|b;
 if r<=limit {Some(r)} else {None}
}
}

static FIXED: Backend = Backend {
    read: fixed_read,
    write: fixed_write,
    seek: |f, off, whence| seek(f, off, whence, state(f).cap),
    close: |_| 0,
};
static GROWING: Backend = Backend {
    read: |_, _, _| 0,
    write: growing_write,
    seek: |f, off, whence| seek(f, off, whence, LIMIT),
    close: |_| 0,
};
static WIDE: Backend = Backend {
    read: |_, _, _| 0,
    write: wide_write,
    seek: |f, off, whence| {
        let to = seek(f, off, whence, WIDE_LIMIT);
        if to >= 0 {
            state(f).partial = 0;
        }
        to
    },
    close: |_| 0,
};
static SOURCE: Backend = Backend {
    read: source_read,
    write: |_, _, _| 0,
    seek: |_, _, _| -1,
    close: |_| 0,
};

/// An area of `cap` elements with `len` in use. A growing one tells the
/// program about its storage and its position.
struct Memory {
    data: *mut u8,
    cap: usize,
    pos: usize,
    len: usize,
    append: bool,
    slots: (*mut *mut u8, *mut usize),
    /// Conversion state of a multibyte character that is not complete.
    partial: u32,
}
// The lock of the stream serializes access, and no call below reenters it.
#[allow(clippy::mut_from_ref)]
fn state(f: &File) -> &mut Memory {
    unsafe { &mut *f.cookie.get().cast() }
}
fn seek(f: &File, off: i64, whence: i32, cap: usize) -> i64 {
    let m = state(f);
    let Some(to) = position(m.pos, m.len, cap, off, whence) else {
        return fail(EINVAL, -1);
    };
    m.pos = to;
    to as i64
}
impl Memory {
    /// Copy up to `n` bytes from the current position.
    unsafe fn read(&mut self, dst: *mut u8, n: usize) -> usize {
        let n = available(self.pos, self.len, n);
        if n != 0 {
            unsafe { ptr::copy(self.data.add(self.pos), dst, n) };
            self.pos += n;
        }
        n
    }
    /// Make room for `n` more elements of `width` bytes. New storage is zero.
    fn reserve(&mut self, n: usize, width: usize) -> bool {
        let limit = LIMIT / width;
        let Some(cap) = storage(self.cap as u64, self.pos as u64, n as u64, limit as u64) else {
            if width == 1 {
                errno(ENOMEM);
            }
            return false;
        };
        let cap = cap as usize;
        if cap != self.cap {
            let next = unsafe { realloc(self.data.cast(), cap * width) }.cast::<u8>();
            if next.is_null() {
                return false;
            }
            unsafe {
                next.add(self.cap * width)
                    .write_bytes(0, (cap - self.cap) * width);
                self.slots.0.write(next);
            }
            self.data = next;
            self.cap = cap;
        }
        true
    }
    fn advance(&mut self, n: usize) {
        self.pos += n;
        self.len = self.len.max(self.pos);
        unsafe { self.slots.1.write(self.pos) };
    }
}
fn fixed_read(f: &File, dst: *mut u8, n: usize) -> usize {
    let m = state(f);
    let got = unsafe { m.read(dst, n) };
    if got < n {
        f.raise(F_EOF);
    }
    f.fill(unsafe { m.read(f.buf.get(), f.buf_size.get()) });
    got
}
fn fixed_write(f: &File, p: *const u8, n: usize) -> usize {
    if !f.send_pending() {
        return 0;
    }
    let m = state(f);
    if m.append {
        m.pos = m.len;
    }
    let n = available(m.pos, m.cap, n);
    if n != 0 {
        unsafe { ptr::copy(p, m.data.add(m.pos), n) };
        m.pos += n;
    }
    if m.pos > m.len {
        m.len = m.pos;
        if m.len < m.cap {
            unsafe { m.data.add(m.len).write(0) };
        } else if f.has(F_NORD) {
            unsafe { m.data.add(m.cap - 1).write(0) };
        }
    }
    n
}
fn growing_write(f: &File, p: *const u8, n: usize) -> usize {
    if !f.send_pending() {
        return 0;
    }
    let m = state(f);
    if !m.reserve(n, 1) {
        return 0;
    }
    if n != 0 {
        unsafe { ptr::copy(p, m.data.add(m.pos), n) };
    }
    m.advance(n);
    n
}
fn wide_write(f: &File, p: *const u8, n: usize) -> usize {
    if !f.send_pending() {
        return 0;
    }
    let m = state(f);
    if !m.reserve(n, 4) {
        return 0;
    }
    // At most one character per byte, so `reserve` made room for all.
    let out = unsafe { m.data.cast::<i32>().add(m.pos) };
    let mut count = 0;
    for &b in unsafe { bytes(p, n) } {
        match wide_streams::decode_byte(f, b, &mut m.partial) {
            wide_streams::Decoded::Bad => return 0,
            wide_streams::Decoded::More => {}
            wide_streams::Decoded::Char(c) => {
                unsafe { out.add(count).write(c) };
                if c == 0 {
                    break;
                }
                count += 1;
            }
        }
    }
    m.advance(count);
    n
}
/// Reads the wide string in pieces that fill the buffer. The end and a
/// character without an encoding stop the scan without a stream status.
fn source_read(f: &File, dst: *mut u8, n: usize) -> usize {
    let at = f.cookie.get().cast::<*const i32>();
    let mut src = unsafe { at.read() };
    if src.is_null() {
        return 0;
    }
    let room = unsafe { core::slice::from_raw_parts_mut(f.buf.get(), f.buf_size.get()) };
    let Some(got) = wide_streams::encode_piece(&mut src, room, f.encoding.get()) else {
        f.stop_reading();
        return 0;
    };
    unsafe { at.write(src) };
    f.fill(got);
    if n == 0 || got == 0 {
        return 0;
    }
    unsafe { f.take(dst, 1) };
    1
}
/// Run a scan over a terminated wide string with a stream that exists only
/// for this call.
pub(crate) unsafe fn with_scan_source<T>(
    mut src: *const i32,
    run: impl FnOnce(*const c_void) -> T,
) -> T {
    let mut buf = [0u8; 256 + UNGET];
    let start = buf.as_mut_ptr().wrapping_add(UNGET);
    let f = File::new(-1, F_NOWR, &SOURCE, start, 256);
    f.cookie.set((&raw mut src).cast());
    run(ptr::from_ref(&f).cast())
}

/// # Safety
/// `buf` is null or has `size` bytes that live until the stream is closed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fmemopen(buf: *mut u8, size: usize, mode: *const u8) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(mode, Ghost::assume_new()) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    let private = buf.is_null();
    if private && size > LIMIT {
        return fail(ENOMEM, ptr::null_mut());
    }
    let size = size.min(LIMIT);
    let memory = Memory {
        data: buf,
        cap: size,
        pos: 0,
        len: 0,
        append: m.append,
        slots: (ptr::null_mut(), ptr::null_mut()),
        partial: 0,
    };
    let extra = if private { size } else { 0 };
    let p = create(-1, permissions(m.access), &FIXED, memory, extra);
    if p.is_null() {
        return ptr::null_mut();
    }
    let state = unsafe { &mut (*p).state };
    if private {
        state.data = unsafe { p.add(1) }.cast();
        unsafe { state.data.write_bytes(0, size) };
    }
    if m.flags & O_CREAT == 0 {
        state.len = size;
    } else if m.append {
        state.len = unsafe { cstr_len(state.data, size, Ghost::assume_new()) };
        state.pos = state.len;
    } else if m.access & RD != 0 && size != 0 {
        unsafe { state.data.write(0) };
    }
    link(p.cast())
}
fn growing<T>(slot: *mut *mut T, size: *mut usize, backend: &'static Backend) -> *mut File {
    let data = unsafe { malloc(size_of::<T>()) }.cast::<T>();
    if data.is_null() {
        return ptr::null_mut();
    }
    let memory = Memory {
        data: data.cast(),
        cap: 0,
        pos: 0,
        len: 0,
        append: false,
        slots: (slot.cast(), size),
        partial: 0,
    };
    let p = create(-1, F_NORD, backend, memory, 0);
    unsafe {
        if p.is_null() {
            free(data.cast());
        } else {
            data.write_bytes(0, 1);
            slot.write(data);
            size.write(0);
        }
    }
    p.cast()
}
/// # Safety
/// Both slots are writable until the stream is closed. The program then owns
/// the storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn open_memstream(slot: *mut *mut u8, size: *mut usize) -> *mut c_void {
    let p = growing(slot, size, &GROWING);
    if p.is_null() {
        return p.cast();
    }
    unsafe { (*p).mode.set(-1) };
    link(p)
}
/// # Safety
/// As for open_memstream.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn open_wmemstream(slot: *mut *mut i32, size: *mut usize) -> *mut c_void {
    let p = growing(slot, size, &WIDE);
    if p.is_null() {
        return p.cast();
    }
    unsafe {
        (*p).buf_size.set(0);
        (*p).orient(1);
    }
    link(p)
}
