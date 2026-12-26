//! Local byte-buffer questions and resource records. No network or resolver.
use super::wire::{ns_get16, ns_get32};
use super::wire_names::{dn_skipname, ns_name_uncompress};
use core::{ffi::c_char, ptr::null};
use vstd::prelude::*;

#[repr(C)]
pub struct Msg {
    begin: *const u8,
    end: *const u8,
    id: u16,
    flags: u16,
    counts: [u16; 4],
    sections: [*const u8; 4],
    section: i32,
    record: i32,
    cursor: *const u8,
}

#[repr(C)]
pub struct Record {
    name: [c_char; 1025],
    kind: u16,
    class: u16,
    ttl: u32,
    rdlength: u16,
    rdata: *const u8,
}

const _: () = assert!(
    core::mem::size_of::<Msg>() == 80
        && core::mem::offset_of!(Msg, sections) == 32
        && core::mem::offset_of!(Msg, cursor) == 72
        && core::mem::size_of::<Record>() == 1048
        && core::mem::offset_of!(Record, kind) == 1026
        && core::mem::offset_of!(Record, ttl) == 1032
        && core::mem::offset_of!(Record, rdata) == 1040
);

verus! {

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Flag {
    mask: i32,
    shift: i32,
}



#[derive(Clone, Copy)]
struct Buffer {
    begin: *const u8,
    len: usize,
}
const fn flags()->(r:[Flag;16])
    ensures r[0].mask==0x8000 && r[0].shift==15,
        r[1].mask==0x7800 && r[1].shift==11,
        forall|i:int| 2<=i<=8 ==> #[trigger] r[i].shift==12-i,
        r[2].mask==0x0400 && r[3].mask==0x0200 && r[4].mask==0x0100
            && r[5].mask==0x0080 && r[6].mask==0x0040 && r[7].mask==0x0020
            && r[8].mask==0x0010,
        r[9].mask==15 && r[9].shift==0,
        forall|i:int| 10<=i<16 ==> #[trigger] r[i].mask==0 && r[i].shift==0
{
    let z=Flag{mask:0,shift:0};
    [
        Flag{mask:0x8000,shift:15},Flag{mask:0x7800,shift:11},
        Flag{mask:0x0400,shift:10},Flag{mask:0x0200,shift:9},
        Flag{mask:0x0100,shift:8},Flag{mask:0x0080,shift:7},
        Flag{mask:0x0040,shift:6},Flag{mask:0x0020,shift:5},
        Flag{mask:0x0010,shift:4},Flag{mask:0x000f,shift:0},
        z,z,z,z,z,z,
    ]
}

#[allow(clippy::manual_range_contains)]
fn choose_index(section:i32,requested:i32,current:i32,limit:u16)->(r:Option<i32>)
    ensures r.is_some()==(0<=section<4 && 0<=(if requested == -1 {current}else{requested})<limit),
        r.is_some() ==> r.unwrap()==if requested == -1 {current}else{requested}
{
    let n=if requested == -1 {current}else{requested};
    if 0<=section && section<4 && 0<=n && n<i32::from(limit) {Some(n)} else {None}
}

fn advance(at:usize,len:usize,limit:usize)->(r:Option<usize>)
    ensures r.is_some()==(at as int+len as int<=limit),
        r.is_some() ==> at<=r.unwrap()<=limit && r.unwrap() as int==at as int+len
{
    if at>limit || len>limit-at {None} else {Some(at+len)}
}

fn header_len(question:bool)->(r:usize)
    ensures r==if question {4usize}else{10usize}
{if question {4}else{10}}

fn record_start(name_end:usize,question:bool,limit:usize)->(r:Option<usize>)
    ensures r.is_some()==(name_end as int+(if question {4int}else{10int})<=limit),
        r.is_some() ==> r.unwrap() as int==name_end as int+(if question {4int}else{10int})
{advance(name_end,header_len(question),limit)}

fn next_record(data:usize,length:u16,limit:usize)->(r:Option<usize>)
    ensures r.is_some()==(data as int+length as int<=limit),
        r.is_some() ==> data<=r.unwrap()<=limit && r.unwrap() as int==data as int+length
{advance(data,length as usize,limit)}

fn following_index(index:i32,_limit:u16)->(r:i32)
    requires 0<=index<_limit
    ensures r as int==index as int+1, 0<r<=_limit
{index+1}
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.rel.ro._ns_flagdata")]
pub static _ns_flagdata: [Flag; 16] = flags();

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
fn fail(code: i32) -> i32 {
    unsafe { __errno_location().write(code) };
    -1
}
const SIZE: i32 = 90;
const INDEX: i32 = 19;

impl Buffer {
    unsafe fn at(self, i: usize) -> *const u8 {
        unsafe { self.begin.add(i) }
    }
    unsafe fn u16(self, i: usize) -> u16 {
        unsafe { ns_get16(self.at(i)) as u16 }
    }
    unsafe fn u32(self, i: usize) -> u32 {
        unsafe { ns_get32(self.at(i)) as u32 }
    }
}

verus! {
#[verifier::external_body]
unsafe fn observe_name(b:Buffer,at:usize)->i32
    requires at<=b.len
{
    // Bounds are checked by the existing native name skipper.
    unsafe { dn_skipname(b.at(at), b.at(b.len)) }
}

#[verifier::external_body]
unsafe fn observe_length(b:Buffer,at:usize)->u16
    requires at as int+2<=b.len
{
    // Reuse the independently checked big-endian ns_get16 projection.
    unsafe { b.u16(at) }
}

#[allow(clippy::question_mark)]
unsafe fn skip(start:usize,b:Buffer,question:bool,count:u16)->(r:Option<usize>)
    requires start<=b.len
    ensures r.is_some() ==> start as int+count as int*(if question{5int}else{11int})<=r.unwrap()<=b.len
{
    let mut at=start;
    let mut i=0u16;
    while i<count
        invariant i<=count, start as int+i as int*(if question{5int}else{11int})<=at<=b.len
        decreases count-i
    {
        let span=unsafe { observe_name(b,at) };
        if span<=0 {return None;}
        let Some(name)=advance(at,span as usize,b.len) else {return None;};
        let Some(data)=record_start(name,question,b.len) else {return None;};
        if question {at=data;} else {
            let Some(end)=next_record(data,unsafe {observe_length(b,data-2)},b.len)
                else {return None;};
            at=end;
        }
        i+=1;
    }
    Some(at)
}
}
/// # Safety
/// Same readable C allocation, ptr through (but not including) end. Like the
/// reference, the result is narrowed to int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_skiprr(
    ptr: *const u8,
    end: *const u8,
    section: i32,
    count: i32,
) -> i32 {
    if count == 0 {
        return 0;
    }
    let len = unsafe { end.offset_from(ptr) };
    if len < 0 || count < 0 {
        return fail(SIZE);
    }
    let b = Buffer {
        begin: ptr,
        len: len as usize,
    };
    // Each ordinary section count originates in a uint16_t. Chunk the C
    // standalone interface's signed int range without narrowing its result.
    let mut remaining = count as u32;
    let mut at = 0;
    while remaining > 0 {
        let chunk = remaining.min(u32::from(u16::MAX)) as u16;
        let Some(next) = (unsafe { skip(at, b, section == 0, chunk) }) else {
            return fail(SIZE);
        };
        at = next;
        remaining -= u32::from(chunk);
    }
    at as i32
}

/// # Safety
/// A readable ordinary wire message with an explicit positive allocation
/// extent and a distinct writable ns_msg. Keep the packet alive while in use.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_initparse(msg: *const u8, length: i32, handle: *mut Msg) -> i32 {
    unsafe {
        (&raw mut (*handle).begin).write(msg);
        (&raw mut (*handle).end).write(msg.wrapping_offset(length as isize));
    }
    let Ok(len) = usize::try_from(length) else {
        return fail(SIZE);
    };
    let b = Buffer { begin: msg, len };
    if len < 12 {
        return fail(SIZE);
    }
    unsafe {
        (&raw mut (*handle).id).write(b.u16(0));
        (&raw mut (*handle).flags).write(b.u16(2));
    }
    let mut counts = [0u16; 4];
    for (i, c) in counts.iter_mut().enumerate() {
        *c = unsafe { b.u16(4 + 2 * i) };
    }
    unsafe {
        (&raw mut (*handle).counts).write(counts);
    }
    let sections = unsafe { (&raw mut (*handle).sections).cast::<*const u8>() };
    let mut at = 12;
    for (i, c) in counts.into_iter().enumerate() {
        if c == 0 {
            unsafe { sections.add(i).write(null()) };
        } else {
            unsafe { sections.add(i).write(b.at(at)) };
            let Some(next) = (unsafe { skip(at, b, i == 0, c) }) else {
                return fail(SIZE);
            };
            at = next;
        }
    }
    if at != len {
        return fail(SIZE);
    }
    unsafe {
        (&raw mut (*handle).section).write(4);
        (&raw mut (*handle).record).write(-1);
        (&raw mut (*handle).cursor).write(null());
    }
    0
}

/// # Safety
/// A successfully initialized ns_msg and distinct writable ns_rr. The
/// caller retains the immutable packet and does not edit the parser state.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_parserr(
    handle: *mut Msg,
    section: i32,
    requested: i32,
    rr: *mut Record,
) -> i32 {
    let Ok(i) = usize::try_from(section) else {
        return fail(INDEX);
    };
    if i >= 4 {
        return fail(INDEX);
    }
    let count = unsafe { (&raw const (*handle).counts).cast::<u16>().add(i).read() };
    let start = unsafe {
        (&raw const (*handle).sections)
            .cast::<*const u8>()
            .add(i)
            .read()
    };
    let h = unsafe { &mut *handle };
    if section != h.section {
        h.section = section;
        h.record = 0;
        h.cursor = start;
    }
    let Some(target) = choose_index(section, requested, h.record, count) else {
        return fail(INDEX);
    };
    if target < h.record {
        h.record = 0;
        h.cursor = start;
    }
    let b = Buffer {
        begin: h.begin,
        len: unsafe { h.end.offset_from(h.begin) } as usize,
    };
    let mut at = unsafe { h.cursor.offset_from(b.begin) } as usize;
    if target > h.record {
        let Some(next) = (unsafe { skip(at, b, i == 0, (target - h.record) as u16) }) else {
            return fail(SIZE);
        };
        at = next;
        h.record = target;
        h.cursor = unsafe { b.at(at) };
    }
    let name_out = unsafe { (&raw mut (*rr).name).cast::<c_char>() };
    let n = unsafe { ns_name_uncompress(h.begin, h.end, h.cursor, name_out, 1025) };
    let Ok(n) = usize::try_from(n) else {
        return -1;
    };
    let Some(name) = advance(at, n, b.len) else {
        return fail(SIZE);
    };
    h.cursor = unsafe { b.at(name) };
    let Some(four) = advance(name, 4, b.len) else {
        return fail(SIZE);
    };
    unsafe {
        (&raw mut (*rr).kind).write(b.u16(name));
        (&raw mut (*rr).class).write(b.u16(name + 2));
        h.cursor = b.at(four);
    }
    if i == 0 {
        unsafe {
            (&raw mut (*rr).ttl).write(0);
            (&raw mut (*rr).rdlength).write(0);
            (&raw mut (*rr).rdata).write(null());
        }
    } else {
        let Some(data) = record_start(name, false, b.len) else {
            return fail(SIZE);
        };
        let l = unsafe { b.u16(data - 2) };
        unsafe {
            (&raw mut (*rr).ttl).write(b.u32(four));
            (&raw mut (*rr).rdlength).write(l);
            h.cursor = b.at(data);
        }
        let Some(next) = next_record(data, l, b.len) else {
            return fail(SIZE);
        };
        unsafe {
            (&raw mut (*rr).rdata).write(b.at(data));
            h.cursor = b.at(next);
        }
    }
    h.record = following_index(target, count);
    0
}
