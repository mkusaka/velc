//! Live FILE queries and state transitions. No seek/flush during a purge.
use super::*;
use vstd::prelude::*;

verus! {
fn external_default(size:usize)->(r:Option<usize>)
 ensures r.is_some()==(8<=size<=isize::MAX),r.is_some() ==> r.unwrap()==size-8
{if 8<=size&&size<=isize::MAX as usize{Some(size-8)}else{None}}
fn remaining(at:usize,end:usize,push:usize)->(r:Option<usize>)
 ensures r.is_some()==(at<=end && end as int-at+push<=usize::MAX),
   r.is_some() ==> r.unwrap() as int==end as int-at+push
{
 if at>end{return None;}
 let buffered=end-at;
 if push>usize::MAX-buffered{None}else{Some(buffered+push)}
}
fn is_active(access:u8,direction:u8,wanted:u8)->(r:bool)
 requires wanted==1 || wanted==2
 ensures r==(access&wanted!=0 && access&(wanted^3)==0 || direction==wanted)
{ (access&wanted!=0 && access&(wanted^3)==0) || direction==wanted }
fn borrowed_window(at:usize,end:usize,cap:usize,back:usize)->(r:Option<(usize,usize)>)
 ensures r.is_some()==(at<end<=cap && cap<=usize::MAX-8 && back<=8),
   r.is_some() ==> r.unwrap().0==at as int+8-back &&
     r.unwrap().1==end as int-at+back && r.unwrap().0+r.unwrap().1==end as int+8
{
 if at>=end || end>cap || cap>usize::MAX-8 || back>8 {return None;}
 Some((at+8-back,end-at+back))
}
fn consume_window(at:usize,end:usize,back:usize,n:usize)->(r:Option<(usize,usize)>)
 ensures r.is_some()==(at<=end && n<=end as int-at+back),
    r.is_some() ==> r.unwrap().0<=back && at<=r.unwrap().1<=end &&
       (back as int-r.unwrap().0)+(r.unwrap().1 as int-at)==n
{
 if at>end {return None;}
 if n<=back {return Some((back-n,at));}
 let tail=n-back;
 if tail>end-at {None} else {Some((0,at+tail))}
}
fn newline_span(bytes:&[u8])->(r:Option<usize>)
 ensures r.is_some() ==> 0<r.unwrap()<=bytes.len() && bytes[r.unwrap()-1]==b'\n',
   forall |j:int| 0<=j<(if r.is_some(){r.unwrap()-1}else{bytes.len() as int}) ==> bytes[j]!=b'\n'
{
 let mut i=0;
 while i<bytes.len()
   invariant i<=bytes.len(), forall |j:int| 0<=j<i ==> bytes[j]!=b'\n'
   decreases bytes.len()-i
 {
    if bytes[i]==b'\n' {return Some(i+1);}
    i+=1;
 }
 None
}
fn line_result(got:isize)->(r:Option<usize>)
 ensures r.is_some()==(got>0),r.is_some() ==> r.unwrap()==got
{if got>0{Some(got as usize)}else{None}}
fn read_allowed(access:u8)->(r:bool)
 ensures r==(access&1!=0)
{access&1!=0}
fn write_allowed(access:u8)->(r:bool)
 ensures r==(access&2!=0)
{access&2!=0}
}
const _: () = assert!(RD == 1 && WR == 2);
fn observe<T>(p: *const c_void, none: T, body: impl FnOnce(&File, &mut Buffer) -> T) -> T {
    let Some(f) = (unsafe { file(p) }) else {
        return none;
    };
    let _guard = f.lock.hold();
    body(f, unsafe { &mut *f.buffer.get() })
}
#[unsafe(no_mangle)]
extern "C" fn __freading(p: *const c_void) -> i32 {
    observe(p, 0, |f, b| {
        i32::from(is_active(f.access.load(Ordering::Relaxed), b.direction, RD))
    })
}
#[unsafe(no_mangle)]
extern "C" fn __fwriting(p: *const c_void) -> i32 {
    observe(p, 0, |f, b| {
        i32::from(is_active(f.access.load(Ordering::Relaxed), b.direction, WR))
    })
}
#[unsafe(no_mangle)]
extern "C" fn __freadable(p: *const c_void) -> i32 {
    observe(p, 0, |f, _| {
        i32::from(read_allowed(f.access.load(Ordering::Relaxed)))
    })
}
#[unsafe(no_mangle)]
extern "C" fn __fwritable(p: *const c_void) -> i32 {
    observe(p, 0, |f, _| {
        i32::from(write_allowed(f.access.load(Ordering::Relaxed)))
    })
}
#[unsafe(no_mangle)]
extern "C" fn __flbf(p: *const c_void) -> i32 {
    observe(p, 0, |_, b| i32::from(b.line))
}
#[unsafe(no_mangle)]
extern "C" fn __fbufsize(p: *const c_void) -> usize {
    observe(p, 0, |_, b| b.cap)
}
#[unsafe(no_mangle)]
extern "C" fn __fpending(p: *const c_void) -> usize {
    observe(p, 0, |_, b| b.used)
}
#[unsafe(no_mangle)]
extern "C" fn __freadahead(p: *const c_void) -> usize {
    observe(p, 0, |f, b| {
        remaining(b.read_at, b.read_end, unsafe { (*f.pushback.get()).1 }).unwrap_or(0)
    })
}
// The borrower must hold flockfile across both the access and the optional
// cursor advance (or otherwise provide exclusive access). The pointer must
// not survive any mutating stream operation or any end of its storage life.
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadptr(p: *const c_void, size: *mut usize) -> *const u8 {
    observe(p, ptr::null(), |f, b| {
        let (back, n) = unsafe { &*f.pushback.get() };
        let Some(bytes) = back
            .get(UNGET.saturating_sub(*n)..)
            .filter(|s| s.len() == *n)
        else {
            return ptr::null();
        };
        if let Some((start, total)) = borrowed_window(b.read_at, b.read_end, b.cap, *n) {
            // Buffered backing arrays reserve UNGET bytes before data, so this
            // prepends pushback without relocation or movement of unread data.
            let dst = unsafe { b.data.sub(UNGET).add(start) };
            unsafe {
                ptr::copy_nonoverlapping(bytes.as_ptr(), dst, *n);
                size.write(total);
            }
            dst.cast_const()
        } else if b.read_at == b.read_end && *n != 0 {
            unsafe { size.write(*n) };
            bytes.as_ptr()
        } else {
            ptr::null()
        }
    })
}
#[unsafe(no_mangle)]
extern "C" fn __freadptrinc(p: *const c_void, n: usize) {
    observe(p, (), |f, b| {
        let back = unsafe { &mut (*f.pushback.get()).1 };
        if let Some((left, at)) = consume_window(b.read_at, b.read_end, *back, n) {
            *back = left;
            b.read_at = at;
        }
    });
}
/// A live narrow FILE and writable length slot. The returned bytes are
/// borrowed from the FILE and remain valid until its next mutation or close.
#[unsafe(no_mangle)]
unsafe extern "C" fn fgetln(stream: *const c_void, len: *mut usize) -> *mut u8 {
    let Some(f) = (unsafe { file(stream) }) else {
        return fail(EBADF, ptr::null_mut());
    };
    let _guard = f.lock.hold();
    if len.is_null() {
        return fail(EINVAL, ptr::null_mut());
    }
    if !f.accepts(RD) {
        return ptr::null_mut();
    }

    let mut n = 0;
    let mut window = unsafe { __freadptr(stream, &mut n) };
    if window.is_null() {
        // Trigger only one ordinary read/refill, then put back that byte.
        // Sticky EOF and errors leave the caller's length untouched.
        let head = one_input(f);
        if head < 0 || push_scan_byte(f, head) < 0 {
            return ptr::null_mut();
        }
        window = unsafe { __freadptr(stream, &mut n) };
    }
    if !window.is_null() {
        let bytes = unsafe { core::slice::from_raw_parts(window, n) };
        if let Some(line) = newline_span(bytes) {
            __freadptrinc(stream, line);
            unsafe { len.write(line) };
            return window.cast_mut();
        }
    }

    let (pointer, capacity) = unsafe { &mut *f.line_storage.get() };
    let got = unsafe { __velc_raw_getdelim(pointer, capacity, i32::from(b'\n'), stream) };
    let Some(n) = line_result(got) else {
        return ptr::null_mut();
    };
    unsafe { len.write(n) };
    *pointer
}
#[unsafe(no_mangle)]
extern "C" fn __fseterr(p: *const c_void) {
    observe(p, (), |f, _| f.error.store(true, Ordering::Relaxed));
}
#[unsafe(no_mangle)]
extern "C" fn __fpurge(p: *const c_void) -> i32 {
    observe(p, -1, |f, b| {
        b.used = 0;
        b.read_at = 0;
        b.read_end = 0;
        b.direction = 0;
        unsafe {
            (*f.pushback.get()).1 = 0;
        }
        0
    })
}
core::arch::global_asm!(".weak fpurge", ".set fpurge,__fpurge");
#[unsafe(no_mangle)]
extern "C" fn __fsetlocking(_stream: *const c_void, _mode: i32) -> i32 {
    // musl's compatibility query deliberately leaves its locking policy unchanged.
    0
}
#[unsafe(no_mangle)]
extern "C" fn _flushlbf() {
    // musl's historical entrypoint flushes all streams, not just line mode.
    unsafe {
        fflush(ptr::null());
    }
}
#[unsafe(no_mangle)]
extern "C" fn setlinebuf(p: *const c_void) {
    observe(p, (), |_, b| {
        b.line = b.cap != 0;
        b.stdout_probe = false;
    });
}
#[unsafe(no_mangle)]
unsafe extern "C" fn setbuffer(p: *const c_void, buffer: *mut u8, size: usize) {
    observe(p, (), |f, b| {
        if !f.started.load(Ordering::Relaxed) {
            if buffer.is_null() {
                let old = core::mem::replace(b, Buffer::empty());
                if old.owned {
                    unsafe {
                        free(old.base.cast());
                    }
                }
            } else if let Some(cap) = external_default(size) {
                let mut new = Buffer::empty();
                new.cap = cap;
                new.default_read = cap != 0 && file_cookie(f).is_some();
                new.base = buffer;
                new.data = unsafe { buffer.add(8) };
                let old = core::mem::replace(b, new);
                if old.owned {
                    unsafe {
                        free(old.base.cast());
                    }
                }
            }
        }
        b.line = false;
        b.stdout_probe = false;
    });
}

// Optional high-byte reference profile. Normal getdelim uses unsigned equality
// for both refill and cache. This path models the pinned signed-char loop,
// including its allocation and one-byte pushback boundaries; independent of
// the standard fast path and absent in that build.
#[cfg(velc_getdelim_musl126)]
verus! {
fn legacy_growth(i:usize,k:usize,room:usize,found:bool)->(r:Option<(usize,usize)>)
    ensures r.is_some() <==> (i as int+k<=isize::MAX && (i as int+k<room || i as int+k+2<=isize::MAX)),
      r.is_some() ==> {
        let (min, wanted)=r.unwrap();
        if i as int+k<room {min==0 && wanted==0} else {
          min==i as int+k+2 && min<=wanted<=isize::MAX &&
          wanted==if !found && min < usize::MAX/4 {min as int+min as int/2} else {min as int}
        }
      }
{
    let max=isize::MAX as usize;
    if i>max || k>max-i {return None}
    let used=i+k;
    if used<room {return Some((0,0))}
    if used>max-2 {return None}
    let min=used+2;
    let wanted=if !found && min<usize::MAX/4 {min+min/2} else {min};
    Some((min,wanted))
}
fn legacy_admit(i:usize,room:usize)->(r:bool)
    ensures r <==> i as int+1<room,
{ i<room && room-i>1 }
fn legacy_fresh_equal(c:u8,d:u8)->(r:bool)
    ensures r==(c==d && c<128), d>=128 ==> !r,
{
    let c_signed=c as i8 as i32;
    assert((c_signed==(d as i32))==(c==d && c<128)) by(bit_vector)
        requires c_signed==(c as i8 as i32);
    c_signed==i32::from(d)
}
fn legacy_failed_prefix(i:usize,_k:usize,room:usize)->(r:usize)
    requires i<=room, room as int<=i as int+_k,
    ensures r==room-i, r<=_k,
{ room-i }
}

#[cfg(velc_getdelim_musl126)]
pub(super) unsafe fn getdelim_legacy(
    f: &File,
    line: *mut *mut u8,
    cap: *mut usize,
    delim: u8,
) -> isize {
    let stream = core::ptr::from_ref(f).cast();
    let (mut p, mut room) = unsafe { (*line, *cap) };
    if p.is_null() {
        room = 0;
        unsafe { cap.write(0) };
    }
    if room > isize::MAX as usize {
        f.error.store(true, Ordering::Relaxed);
        return fail(EOVERFLOW, -1);
    }
    let mut i = 0;
    loop {
        let mut avail = 0;
        let cache = unsafe { __freadptr(stream, &mut avail) };
        let (k, found) = if cache.is_null() {
            (0, false)
        } else {
            delimiter_span(unsafe { core::slice::from_raw_parts(cache, avail) }, delim)
        };
        let Some((min, wanted)) = legacy_growth(i, k, room, found) else {
            f.error.store(true, Ordering::Relaxed);
            return fail(EOVERFLOW, -1);
        };
        if min != 0 {
            let mut q = unsafe { realloc(p.cast(), wanted) }.cast::<u8>();
            let mut size = wanted;
            if q.is_null() {
                // The pinned path retries even when both requests are equal.
                q = unsafe { realloc(p.cast(), min) }.cast::<u8>();
                size = min;
            }
            if q.is_null() {
                let take = legacy_failed_prefix(i, k, room);
                if take != 0 {
                    unsafe { ptr::copy_nonoverlapping(cache, p.add(i), take) };
                    __freadptrinc(stream, take);
                }
                f.error.store(true, Ordering::Relaxed);
                // In this branch allocations never published replacement
                // storage. Failure consumes only the fitting cached prefix.
                return fail(ENOMEM, -1);
            }
            p = q;
            room = size;
            unsafe {
                line.write(p);
                cap.write(room);
            }
        }
        if k != 0 {
            unsafe { ptr::copy_nonoverlapping(cache, p.add(i), k) };
            __freadptrinc(stream, k);
            i += k;
        }
        if found {
            break;
        }
        let c = one_input(f);
        if c < 0 {
            if i == 0 || !f.eof.load(Ordering::Relaxed) {
                return -1;
            }
            break;
        }
        if !legacy_admit(i, room) {
            if push_scan_byte(f, c) < 0 {
                f.error.store(true, Ordering::Relaxed);
                return fail(EIO, -1);
            }
        } else {
            let c = c as u8;
            unsafe { p.add(i).write(c) };
            i += 1;
            if legacy_fresh_equal(c, delim) {
                break;
            }
        }
    }
    unsafe { p.add(i).write(0) };
    i as isize
}
