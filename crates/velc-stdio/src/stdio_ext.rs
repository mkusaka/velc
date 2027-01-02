//! Queries of a stream and direct access to its buffer. As in the reference
//! only fgetln locks: the caller serializes the others.
use super::*;
#[cfg(verus_keep_ghost)]
use crate::buffer::{Contents, there};
use crate::buffer::{READ_END_OFFSET, READ_POS_OFFSET};
#[cfg(verus_keep_ghost)]
use velc_base::caller::in_allocation;
use vstd::raw_ptr::{PointsTo, ptr_mut_ref, ptr_mut_write, ptr_ref};

#[cfg(kani)]
#[path = "../../../verification/bounded/stdio.rs"]
pub(super) mod bounded;

verus! {
pub(crate) const FLAG_OFFSET: usize = 16;
pub(crate) const LINE_OFFSET: usize = 36;
pub(crate) const BUFFER_OFFSET: usize = 40;
const FRONT_OFFSET: usize = 40;
const END_OFFSET: usize = 48;
const NO_READ: u32 = 4;
const NO_WRITE: u32 = 8;
const ERROR_BIT: u32 = 32;

pub(crate) open spec fn field_at<T>(p: *const u8, off: usize, field: &PointsTo<T>) -> bool {
    p@.addr + off <= usize::MAX && field.is_init() &&
        field.ptr() == p.with_addr((p@.addr + off) as usize) as *mut T
}

#[inline(always)]
fn read_field<T: Copy>(p: *const u8, off: usize, Tracked(field): Tracked<&PointsTo<T>>) -> (r: T)
    requires field_at(p, off, field),
    ensures r == field.value(),
{
    *ptr_ref(p.with_addr(p.addr() + off) as *const T, Tracked(field))
}
}
const _: () = assert!(FLAG_OFFSET == core::mem::offset_of!(File, flags));
const _: () = assert!(NO_READ == F_NORD && NO_WRITE == F_NOWR && ERROR_BIT == F_ERR);
const _: () = assert!(LINE_OFFSET == core::mem::offset_of!(File, line_byte));
const _: () = assert!(BUFFER_OFFSET == core::mem::offset_of!(File, buffer));
const _: () = assert!(
    FRONT_OFFSET == BUFFER_OFFSET + READ_POS_OFFSET
        && END_OFFSET == BUFFER_OFFSET + READ_END_OFFSET
);
const _: () = assert!(core::mem::size_of::<Tracked<&PointsTo<u32>>>() == 0);
const _: () = assert!(core::mem::size_of::<Tracked<&PointsTo<i32>>>() == 0);

verus! {
/// # Safety
/// Borrow only the aligned initialized flags word of a live stream, unchanged during the call.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadable(p: *const u8, Tracked(flags): Tracked<&PointsTo<u32>>) -> (r: i32)
    requires field_at(p, FLAG_OFFSET, flags),
    ensures r == if flags.value() & NO_READ == 0 { 1i32 } else { 0i32 },
{
    (read_field::<u32>(p, FLAG_OFFSET, Tracked(flags)) & NO_READ == 0u32) as i32
}

/// # Safety
/// Borrow only the aligned initialized flags word of a live stream, unchanged during the call.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __fwritable(p: *const u8, Tracked(flags): Tracked<&PointsTo<u32>>) -> (r: i32)
    requires field_at(p, FLAG_OFFSET, flags),
    ensures r == if flags.value() & NO_WRITE == 0 { 1i32 } else { 0i32 },
{
    (read_field::<u32>(p, FLAG_OFFSET, Tracked(flags)) & NO_WRITE == 0u32) as i32
}

/// # Safety
/// Borrow only the aligned initialized line-buffering word of a live stream, unchanged during the call.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __flbf(p: *const u8, Tracked(line): Tracked<&PointsTo<i32>>) -> (r: i32)
    requires field_at(p, LINE_OFFSET, line),
    ensures r == if line.value() >= 0 { 1i32 } else { 0i32 },
{
    (read_field::<i32>(p, LINE_OFFSET, Tracked(line)) >= 0i32) as i32
}

#[inline(always)]
fn borrow_buffer(p: *const u8, Tracked(buffer): Tracked<&PointsTo<Buffer>>) -> (r: &Buffer)
    requires field_at(p, BUFFER_OFFSET, buffer),
    ensures *r == buffer.value(),
{
    ptr_ref(p.with_addr(p.addr() + BUFFER_OFFSET) as *const Buffer, Tracked(buffer))
}

/// # Safety
/// Borrow the aligned initialized flags word of a live stream and, if it permits
/// writing, the aligned, initialized, valid `Buffer` metadata. The caller excludes
/// mutation and conflicting access to either loan for the call.
/// See [I32](../../../docs/assumptions.md#what-comes-from-c-callers-files-and-the-network).
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __freading(p: *const u8, Tracked(flags): Tracked<&PointsTo<u32>>,
    Tracked(buffer): Tracked<Option<&PointsTo<Buffer>>>) -> (r: i32)
    requires
        field_at(p, FLAG_OFFSET, flags),
        flags.value() & NO_WRITE == 0 ==> buffer is Some && field_at(p, BUFFER_OFFSET, buffer->0),
    ensures
        r == if flags.value() & NO_WRITE != 0 || buffer->0.value()@.reading { 1i32 } else { 0i32 },
{
    let reading = if read_field::<u32>(p, FLAG_OFFSET, Tracked(flags)) & NO_WRITE != 0u32 {
        true
    } else {
        let tracked field = buffer.tracked_unwrap();
        borrow_buffer(p, Tracked(field)).reading()
    };
    reading as i32
}

/// # Safety
/// Borrow the aligned initialized flags word of a live stream and, if it permits
/// reading, the aligned, initialized, valid `Buffer` metadata. The caller excludes
/// mutation and conflicting access to either loan for the call.
/// See [I32](../../../docs/assumptions.md#what-comes-from-c-callers-files-and-the-network).
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __fwriting(p: *const u8, Tracked(flags): Tracked<&PointsTo<u32>>,
    Tracked(buffer): Tracked<Option<&PointsTo<Buffer>>>) -> (r: i32)
    requires
        field_at(p, FLAG_OFFSET, flags),
        flags.value() & NO_READ == 0 ==> buffer is Some && field_at(p, BUFFER_OFFSET, buffer->0),
    ensures
        r == if flags.value() & NO_READ != 0 || buffer->0.value()@.writing { 1i32 } else { 0i32 },
{
    let writing = if read_field::<u32>(p, FLAG_OFFSET, Tracked(flags)) & NO_READ != 0u32 {
        true
    } else {
        let tracked field = buffer.tracked_unwrap();
        borrow_buffer(p, Tracked(field)).writing()
    };
    writing as i32
}

/// # Safety
/// Borrow the aligned, initialized, valid `Buffer` metadata of a live stream.
/// The caller excludes mutation and conflicting access to the loan for the call.
/// See [I31](../../../docs/assumptions.md#what-comes-from-c-callers-files-and-the-network).
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __fbufsize(p: *const u8, Tracked(buffer): Tracked<&PointsTo<Buffer>>) -> (r: usize)
    requires field_at(p, BUFFER_OFFSET, buffer),
    ensures r == buffer.value()@.capacity,
{
    borrow_buffer(p, Tracked(buffer)).capacity()
}

/// # Safety
/// Borrow the aligned, initialized, valid `Buffer` metadata of a live stream.
/// The caller excludes mutation and conflicting access to the loan for the call.
/// See [I31](../../../docs/assumptions.md#what-comes-from-c-callers-files-and-the-network).
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __fpending(p: *const u8, Tracked(buffer): Tracked<&PointsTo<Buffer>>) -> (r: usize)
    requires field_at(p, BUFFER_OFFSET, buffer),
    ensures r == buffer.value()@.pending.len(),
{
    borrow_buffer(p, Tracked(buffer)).pending()
}

/// # Safety
/// Borrow the aligned, initialized, valid `Buffer` metadata of a live stream.
/// The caller excludes mutation and conflicting access to the loan for the call.
/// See [I31](../../../docs/assumptions.md#what-comes-from-c-callers-files-and-the-network).
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadahead(p: *const u8, Tracked(buffer): Tracked<&PointsTo<Buffer>>) -> (r: usize)
    requires field_at(p, BUFFER_OFFSET, buffer),
    ensures r == buffer.value()@.unread.len(),
{
    borrow_buffer(p, Tracked(buffer)).unread()
}
}
const _: () = assert!(core::mem::size_of::<Tracked<&PointsTo<Buffer>>>() == 0);
const _: () = assert!(core::mem::size_of::<Tracked<Option<&PointsTo<Buffer>>>>() == 0);

verus! {
/// Borrow the unread window until the next operation. Only the two cursors are read.
/// An empty window does not touch size; otherwise it may reside in the backing buffer.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadptr(p: *const u8, out_size: *mut usize, Tracked(front): Tracked<&PointsTo<*mut u8>>,
    Tracked(end): Tracked<&PointsTo<*mut u8>>, Tracked(slot): Tracked<&mut Option<PointsTo<usize>>>) -> (r: *const u8)
    requires field_at(p, FRONT_OFFSET, front), field_at(p, END_OFFSET, end),
        front.value()@.addr <= end.value()@.addr,
        front.value()@.addr < end.value()@.addr ==> front.value()@.addr != 0 &&
            in_allocation(front.value(), end.value()@.addr - front.value()@.addr) &&
            *old(slot) is Some && old(slot)->0.ptr() == out_size,
    ensures if front.value()@.addr == end.value()@.addr {
        r == ptr::null::<u8>() && *final(slot) == *old(slot)
    } else {
        r == front.value() as *const u8 && r@.addr != 0 &&
        *final(slot) is Some && final(slot)->0.ptr() == out_size && final(slot)->0.is_init() &&
        final(slot)->0.value() == end.value()@.addr - front.value()@.addr
    },
{
    let high = read_field::<*mut u8>(p, END_OFFSET, Tracked(end));
    let low = read_field::<*mut u8>(p, FRONT_OFFSET, Tracked(front));
    let n = high.addr() - low.addr();
    if n == 0 { return ptr::null(); }
    ptr_mut_write(out_size, Tracked(slot.tracked_borrow_mut()), n);
    let returned = read_field::<*mut u8>(p, FRONT_OFFSET, Tracked(front));
    returned as *const u8
}

spec fn skipped_window(b: Buffer, a: Buffer, n: usize) -> bool {
    let k = if n < b@.unread.len() { n as int } else { b@.unread.len() as int };
    &&& a@ == (Contents { unread: b@.unread.skip(k), spare: b@.spare + k, ..b@ })
    &&& a.front_ptr() == there(b.front_ptr(), b.front_ptr()@.addr + k)
}

#[inline(always)]
fn skip_borrowed_window(f: &mut Buffer, n: usize)
    ensures skipped_window(*old(f), *final(f), n),
{
    f.skip(n);
}

/// Skip bytes of the window. More than it has only empty it.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __freadptrinc(p: *const u8, n: usize, Tracked(buffer): Tracked<&mut PointsTo<Buffer>>)
    requires field_at(p, BUFFER_OFFSET, old(buffer)),
    ensures final(buffer).ptr() == old(buffer).ptr(), final(buffer).is_init(),
        skipped_window(old(buffer).value(), final(buffer).value(), n),
{
    let f = ptr_mut_ref(p.with_addr(p.addr() + BUFFER_OFFSET) as *mut Buffer, Tracked(buffer));
    skip_borrowed_window(f, n);
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __fseterr(p: *const u8, Tracked(flags): Tracked<&mut PointsTo<u32>>)
    requires field_at(p, FLAG_OFFSET, old(flags)),
    ensures final(flags).ptr() == old(flags).ptr(), final(flags).is_init(),
        final(flags).value() == old(flags).value() | ERROR_BIT,
{
    let f = read_field::<u32>(p, FLAG_OFFSET, Tracked(&*flags));
    let at = p.with_addr(p.addr() + FLAG_OFFSET) as *mut u32;
    ptr_mut_write(at, Tracked(flags), f | ERROR_BIT);
}

spec fn purged_window(b: Buffer, a: Buffer) -> bool {
    &&& a@ == (Contents { reading: false, writing: false, unread: Seq::empty(),
        pending: Seq::empty(), spare: 0, room: 0, ..b@ })
    &&& a.front_ptr() == ptr::null_mut::<u8>()
}

#[inline(always)]
fn purge_borrowed_windows(f: &mut Buffer)
    ensures purged_window(*old(f), *final(f)),
{
    f.stop_writing();
    f.stop_reading();
}

#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn __fpurge(p: *const u8, Tracked(buffer): Tracked<&mut PointsTo<Buffer>>) -> (r: i32)
    requires field_at(p, BUFFER_OFFSET, old(buffer)),
    ensures r == 0, final(buffer).ptr() == old(buffer).ptr(), final(buffer).is_init(),
        purged_window(old(buffer).value(), final(buffer).value()),
{
    let f = ptr_mut_ref(p.with_addr(p.addr() + BUFFER_OFFSET) as *mut Buffer, Tracked(buffer));
    purge_borrowed_windows(f);
    0
}
}
core::arch::global_asm!(".weak fpurge", ".set fpurge,__fpurge");
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __fsetlocking(_stream: *const u8, _mode: i32) -> (r: i32)
    ensures r == 0,
{
    // As in pinned musl, this compatibility entry does not change locking.
    0
}
}
#[unsafe(no_mangle)]
extern "C" fn _flushlbf() {
    unsafe { fflush(ptr::null()) };
}
verus! {
/// # Safety
/// The caller serializes the live FILE as for setvbuf. No replacement storage is used.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn setlinebuf(p: *const u8,
    Tracked(flags): Tracked<&mut PointsTo<u32>>,
    Tracked(line): Tracked<&mut PointsTo<i32>>,
    Tracked(buffer): Tracked<&mut PointsTo<Buffer>>,
)
    requires config_fields(p, old(flags), old(line), old(buffer)),
    ensures config_fields(p, final(flags), final(line), final(buffer)),
        final(line).value() == if old(buffer).value()@.capacity > 0 { NEWLINE } else { -1i32 },
        final(flags).value() == old(flags).value() | F_SVB,
        final(buffer).value() == old(buffer).value(),
{
    unsafe { setvbuf(p, ptr::null_mut(), 1, 0, Tracked(flags), Tracked(line), Tracked(buffer)) };
}

// Keep the original thin-pointer test in the emitted setbuffer (O13).
#[verifier::external_body]
#[inline(always)]
fn null_storage(buf: *mut u8) -> (r: bool)
    ensures r == (buf@.addr == 0),
    opens_invariants none
    no_unwind
{
    buf.is_null()
}

/// # Safety
/// The live FILE and any replacement storage are as for setvbuf.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn setbuffer(p: *const u8, buf: *mut u8, size: usize,
    Tracked(flags): Tracked<&mut PointsTo<u32>>,
    Tracked(line): Tracked<&mut PointsTo<i32>>,
    Tracked(buffer): Tracked<&mut PointsTo<Buffer>>,
)
    requires config_fields(p, old(flags), old(line), old(buffer)),
        config_storage(old(buffer).value(), buf, size, 0),
    ensures config_fields(p, final(flags), final(line), final(buffer)),
        final(line).value() == -1,
        final(flags).value() == old(flags).value() | F_SVB,
        config_result(old(buffer).value(), final(buffer).value(), buf, size, if buf@.addr == 0 { 2 } else { 0 }),
{
    unsafe { setvbuf(p, buf, if null_storage(buf) { 2 } else { 0 }, size, Tracked(flags), Tracked(line), Tracked(buffer)) };
}
}

/// The line is in the buffer, or in storage of the stream if it was not
/// contiguous there. Either is valid until the next operation.
#[unsafe(no_mangle)]
unsafe extern "C" fn fgetln(stream: *const c_void, len: *mut usize) -> *mut u8 {
    let (f, _guard) = unsafe { locked(stream) };
    unsafe { __velc_raw_ungetc(get_byte(f), stream) };
    let start = f.front();
    // SAFETY: the bytes are not used after this.
    let line = crate::lines_math::delimiter_span(unsafe { f.buffer() }.peek(), b'\n');
    if let (n, true) = line {
        f.skip(n);
        unsafe { len.write(n) };
        return start;
    }
    let mut size = 0;
    let n = unsafe { __velc_raw_getdelim(f.line.as_ptr(), &raw mut size, NEWLINE, stream) };
    if n <= 0 {
        return ptr::null_mut();
    }
    unsafe { len.write(n as usize) };
    f.line.get()
}
