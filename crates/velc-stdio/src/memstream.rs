//! In-memory stream effect adapter. FILE locking and registration live in streams.
use super::*;
use vstd::prelude::*;
const ENOMEM: i32 = 12;
const WIDE_LIMIT: usize = isize::MAX as usize / 4;
const LIMIT: usize = isize::MAX as usize;
const _: () =
    assert!(core::mem::size_of::<usize>() == 8 && core::mem::offset_of!(Managed, state) == 0);
const INLINE: usize = 1024;
const EILSEQ: i32 = 84;
struct WideSource {
    src: *const i32,
    bytes: [u8; 4],
    at: usize,
    end: usize,
    utf: bool,
}
unsafe extern "C" {
    fn __velc_stream_mb_encode(dst: *mut u8, c: i32, utf: bool) -> usize;
    fn __velc_stream_mb_decode(
        dst: *mut i32,
        src: *const u8,
        n: usize,
        state: *mut u32,
        utf: bool,
    ) -> usize;
    fn __ctype_get_mb_cur_max() -> usize;
}
pub(super) struct Memory {
    data: *mut u8,
    cap: usize,
    pos: usize,
    len: usize,
    mode: u8,
    private: bool,
    publication: Option<(*mut *mut u8, *mut usize)>,
    wide: Option<WideSource>,
    wide_sink: Option<(u32, bool)>,
    pub(super) cookie: Option<super::cookie::Cookie>,
}
#[repr(C)]
struct Managed {
    state: Memory,
    io: [u8; INLINE + UNGET],
}
verus! {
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
fn write_end(pos:u64,n:u64)->(r:Option<u64>)
 ensures r.is_some()==(pos as int+n<i64::MAX),
         r.is_some() ==> r.unwrap() as int==pos as int+n
{ if n>=i64::MAX as u64||pos>=i64::MAX as u64-n{None}else{Some(pos+n)} }
fn wide_storage(old:u64,pos:u64,n:u64)->(r:Option<(u64,u64)>)
 requires old<=2305843009213693951
 ensures r.is_some() == (pos as int+n<2305843009213693951),
     r.is_some() ==> pos as int+n<r.unwrap().0 && old<=r.unwrap().0 &&
       r.unwrap().1==4*r.unwrap().0 && r.unwrap().1<=i64::MAX
{
 let limit:u64=2305843009213693951;
 if n>=limit || pos>=limit-n { return None; }
 let needed=pos+n+1;
 let cap=if needed<=old {old}
    else if old<=(limit-1)/2 && old*2+1>needed {old*2+1}
    else {needed};
 Some((cap,cap*4))
}
fn wide_cursor(pos:u64,cap:u64)->(r:Option<u64>)
  ensures r.is_some() == (cap>0 && pos<cap-1),
          r.is_some() ==> r.unwrap()==pos+1 && r.unwrap()<cap
{ if cap>0 && pos<cap-1 {Some(pos+1)} else {None} }
fn storage(old:u64,end:u64)->(r:u64)
 requires old<=i64::MAX,end<i64::MAX
 ensures end<r<=i64::MAX,old<=r
{
 if end<old{old}
 else if old<=(i64::MAX as u64-1)/2 && 2*old+1>end {2*old+1}
 else {end+1}
}
fn next_wide_byte(at:usize,end:usize)->(r:Option<usize>)
    ensures r.is_some()==(at<end<=4),
      r.is_some() ==> r.unwrap()==at+1 && r.unwrap()<=end
{if at<end && end<=4{Some(at+1)}else{None}}
#[allow(clippy::manual_range_contains)]
fn wide_width(n:usize)->(r:Option<usize>)
    ensures r.is_some()==(1<=n<=4),r.is_some() ==> r.unwrap()==n
{if 1<=n&&n<=4{Some(n)}else{None}}
fn release_buffer(private:bool,dynamic:bool,rollback:bool)->(r:bool)
 ensures r==(private || dynamic && rollback)
{private || dynamic && rollback}
}
impl WideSource {
    fn transfer(&mut self, p: *mut u8, n: usize, writing: bool) -> isize {
        // The private, nonbuffered scanner port exclusively requests a
        // single byte. This preserves the FILE reader's one-scalar lookahead
        // without touching subsequent wide input or landing in the read-ahead path.
        if n == 0 {
            return 0;
        }
        if n != 1 || writing {
            return fail(EINVAL, -1);
        }
        if self.at == self.end {
            let c = unsafe { self.src.read() };
            if c == 0 {
                return 0;
            }
            let n = unsafe { __velc_stream_mb_encode(self.bytes.as_mut_ptr(), c, self.utf) };
            let Some(end) = wide_width(n) else {
                return fail(EILSEQ, -1);
            };
            self.src = unsafe { self.src.add(1) };
            self.at = 0;
            self.end = end;
        }
        let Some(next) = next_wide_byte(self.at, self.end) else {
            return fail(EIO, -1);
        };
        let Some(&value) = self.bytes.get(self.at) else {
            return fail(EIO, -1);
        };
        unsafe {
            p.write(value);
        }
        self.at = next;
        1
    }
}
// No FILE registry, descriptor, heap or exit flushing is used. Stack
// lifetimes contain both the transient FILE and the borrowed wchar_t source.
// Only scanner operations run in the closure; the pointer cannot be retained.
#[inline(always)]
pub(crate) unsafe fn with_scan_source<T>(
    src: *const i32,
    run: impl FnOnce(*const c_void) -> T,
) -> T {
    let utf = unsafe { __ctype_get_mb_cur_max() } > 1;
    let mut memory = Memory {
        wide_sink: None,
        cookie: None,
        data: ptr::null_mut(),
        cap: 0,
        pos: 0,
        len: 0,
        mode: b'r',
        private: false,
        publication: None,
        wide: Some(WideSource {
            src,
            bytes: [0; 4],
            at: 0,
            end: 0,
            utf,
        }),
    };
    let file = File::new(-1, RD, false);
    file.memory
        .store(ptr::from_mut(&mut memory), Ordering::Relaxed);
    file.orientation
        .store(if utf { 2 } else { 1 }, Ordering::Relaxed);
    run(ptr::from_ref(&file).cast())
}
impl Memory {
    pub(super) fn seek(&mut self, off: i64, whence: i32) -> i64 {
        let cap = if self.wide_sink.is_some() {
            WIDE_LIMIT
        } else if self.publication.is_some() {
            LIMIT
        } else {
            self.cap
        };
        let Some(to) = position(self.pos, self.len, cap, off, whence) else {
            return fail(EINVAL, -1);
        };
        self.pos = to;
        if let Some((state, _)) = &mut self.wide_sink {
            *state = 0;
        }
        to as i64
    }
    pub(super) fn is_wide_output(&self) -> bool {
        self.wide_sink.is_some()
    }
    pub(super) fn fixed(&self) -> bool {
        self.publication.is_none() && self.cookie.is_none()
    }
    pub(super) fn tell(&self) -> i64 {
        self.pos as i64
    }
    pub(super) fn transfer(&mut self, p: *mut u8, n: usize, writing: bool, access: u8) -> isize {
        if let Some(wide) = &mut self.wide {
            return wide.transfer(p, n, writing);
        }
        if !writing {
            let k = available(self.pos, self.len, n);
            if k > 0 {
                unsafe { ptr::copy(self.data.add(self.pos), p, k) };
                self.pos += k;
            }
            return k as isize;
        }
        if self.wide_sink.is_some() {
            return self.write_wide(p, n);
        }
        if self.mode == b'a' {
            self.pos = self.len;
        }
        let Some((buf, size)) = self.publication else {
            let k = available(self.pos, self.cap, n);
            if k != 0 {
                unsafe { ptr::copy(p, self.data.add(self.pos), k) };
                self.pos += k;
            }
            if self.pos > self.len {
                self.len = self.pos;
                if self.len < self.cap {
                    unsafe { self.data.add(self.len).write(0) };
                } else if access & RD == 0 && self.cap != 0 {
                    unsafe { self.data.add(self.cap - 1).write(0) };
                }
            }
            return k as isize;
        };
        let Some(end) = write_end(self.pos as u64, n as u64) else {
            return fail(EOVERFLOW, -1);
        };
        let cap = storage(self.cap as u64, end) as usize;
        let end = end as usize;
        if cap != self.cap {
            let next = unsafe { realloc(self.data.cast(), cap) }.cast::<u8>();
            if next.is_null() {
                return -1;
            }
            unsafe {
                next.add(self.cap).write_bytes(0, cap - self.cap);
                buf.write(next);
            }
            self.data = next;
            self.cap = cap;
        }
        if n != 0 {
            unsafe { ptr::copy(p, self.data.add(self.pos), n) };
        }
        self.pos = end;
        self.len = self.len.max(end);
        unsafe {
            self.data.add(self.len).write(0);
            size.write(end);
        }
        n as isize
    }
    fn write_wide(&mut self, p: *const u8, n: usize) -> isize {
        let (Some((slot, size)), Some((mut state, utf))) = (self.publication, self.wide_sink)
        else {
            return fail(EIO, -1);
        };
        let Some((cap, bytes)) = wide_storage(self.cap as u64, self.pos as u64, n as u64) else {
            return fail(EOVERFLOW, -1);
        };
        let (cap, bytes) = (cap as usize, bytes as usize);
        if cap != self.cap {
            let next = unsafe { realloc(self.data.cast(), bytes) }.cast::<u8>();
            if next.is_null() {
                return -1;
            }
            unsafe {
                next.add(self.cap * 4).write_bytes(0, bytes - self.cap * 4);
                slot.write(next);
            }
            self.data = next;
            self.cap = cap;
        }
        let mut count = self.pos;
        for i in 0..n {
            let mut wc = 0;
            match unsafe { __velc_stream_mb_decode(&mut wc, p.add(i), 1, &mut state, utf) } {
                usize::MAX => {
                    self.wide_sink = Some((state, utf));
                    return -1;
                }
                x if x == usize::MAX - 1 => {}
                0 => {
                    unsafe { self.data.cast::<i32>().add(count).write(0) };
                    break;
                }
                _ => {
                    let Some(next) = wide_cursor(count as u64, cap as u64) else {
                        return fail(EIO, -1);
                    };
                    unsafe { self.data.cast::<i32>().add(count).write(wc) };
                    count = next as usize;
                }
            }
        }
        self.wide_sink = Some((state, utf));
        self.pos = count;
        self.len = self.len.max(count);
        unsafe {
            self.data.cast::<i32>().add(self.len).write(0);
            size.write(count);
        }
        n as isize
    }
    pub(super) unsafe fn destroy(p: *mut Self, rollback: bool) {
        let m = unsafe { &*p };
        if release_buffer(m.private, m.publication.is_some(), rollback) {
            unsafe { free(m.data.cast()) };
        }
        unsafe { free(p.cast()) };
    }
}
unsafe fn register(memory: Memory, access: u8) -> *mut c_void {
    let m = unsafe { malloc(core::mem::size_of::<Managed>()) }.cast::<Managed>();
    if m.is_null() {
        let e = unsafe { *__errno_location() };
        if release_buffer(memory.private, memory.publication.is_some(), true) {
            unsafe { free(memory.data.cast()) };
        }
        return fail(e, ptr::null_mut());
    }
    unsafe {
        m.write(Managed {
            state: memory,
            io: [0; INLINE + UNGET],
        })
    };
    let state = m.cast::<Memory>();
    let is_cookie = unsafe { (*state).cookie.is_some() };
    let f = allocate(-1, access).cast::<File>();
    if f.is_null() {
        let e = unsafe { *__errno_location() };
        unsafe {
            Memory::destroy(state, true);
            free(f.cast());
        }
        return fail(e, ptr::null_mut());
    }
    unsafe {
        (*f).memory.store(state, Ordering::Relaxed);
        (*f).buffer.get().write(Buffer {
            data: ptr::addr_of_mut!((*m).io).cast::<u8>().add(UNGET),
            cap: if (*state).wide_sink.is_some() {
                0
            } else {
                INLINE
            },
            default_read: is_cookie,
            ..Buffer::empty()
        });
        if let Some((buf, size)) = (*state).publication {
            let orientation = match (*state).wide_sink {
                Some((_, true)) => 2,
                Some((_, false)) => 1,
                None => -1,
            };
            (*f).orientation.store(orientation, Ordering::Relaxed);
            buf.write((*state).data);
            size.write(0);
        }
    }
    link(f);
    f.cast()
}
pub(super) unsafe fn register_cookie(cookie: super::cookie::Cookie, access: u8) -> *mut c_void {
    unsafe {
        register(
            Memory {
                wide_sink: None,
                data: ptr::null_mut(),
                cap: 0,
                pos: 0,
                len: 0,
                mode: b'r',
                private: false,
                publication: None,
                wide: None,
                cookie: Some(cookie),
            },
            access,
        )
    }
}
/// # Safety
/// Caller owns a live, non-aliased size-byte range unless buf is null; write modes require mutable storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fmemopen(buf: *mut u8, size: usize, mode: *const u8) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(mode, Ghost::assume_new()) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    if size > LIMIT {
        return fail(ENOMEM, ptr::null_mut());
    }
    let kind = unsafe { *mode };
    let private = buf.is_null();
    let data = if private {
        unsafe { malloc(size.max(1)).cast::<u8>() }
    } else {
        buf
    };
    if data.is_null() {
        return ptr::null_mut();
    }
    if private && size != 0 {
        unsafe { data.write_bytes(0, size) };
    }
    let len = match kind {
        b'r' => size,
        b'a' => unsafe { cstr_len(data, size, Ghost::assume_new()) },
        _ => 0,
    };
    let f = unsafe {
        register(
            Memory {
                wide_sink: None,
                cookie: None,
                data,
                cap: size,
                pos: if m.append { len } else { 0 },
                len,
                mode: kind,
                private,
                publication: None,
                wide: None,
            },
            m.access,
        )
    };
    if !f.is_null() && kind == b'w' && m.access & RD != 0 && size != 0 {
        unsafe { data.write(0) };
    }
    f
}
/// # Safety
/// Slots remain live and writable for the entire stream lifetime; after close, the final allocation belongs to the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn open_memstream(buf: *mut *mut u8, len: *mut usize) -> *mut c_void {
    let data = unsafe { malloc(1).cast::<u8>() };
    if data.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        data.write(0);
        register(
            Memory {
                wide_sink: None,
                cookie: None,
                data,
                cap: 1,
                pos: 0,
                len: 0,
                mode: b'w',
                private: false,
                publication: Some((buf, len)),
                wide: None,
            },
            WR,
        )
    }
}

/// # Safety
/// Output slots are writable for the lifetime of the FILE. Caller frees the
/// resulting wchar_t allocation on close, never while the FILE owns it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn open_wmemstream(buf: *mut *mut i32, len: *mut usize) -> *mut c_void {
    let data = unsafe { malloc(4).cast::<u8>() };
    if data.is_null() {
        return ptr::null_mut();
    }
    let utf = unsafe { __ctype_get_mb_cur_max() } > 1;
    unsafe {
        data.cast::<i32>().write(0);
        register(
            Memory {
                wide_sink: Some((0, utf)),
                cookie: None,
                data,
                cap: 1,
                pos: 0,
                len: 0,
                mode: b'w',
                private: false,
                publication: Some((buf.cast(), len)),
                wide: None,
            },
            WR,
        )
    }
}
