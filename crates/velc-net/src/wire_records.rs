//! Local byte-buffer questions and resource records. No network or resolver.
use super::wire::{decode16, decode32};
use super::wire_names::{self, message};
use core::ptr::null;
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
    name: [core::ffi::c_char; 1025],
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

/// The index after a record that `choose_index` admitted, which fits.
fn following_index(index:i32)->(r:i32)
    ensures index<i32::MAX ==> r as int==index as int+1
{if index<i32::MAX {index+1} else {index}}

spec fn be16(s:Seq<u8>,at:int)->int {256*(s[at] as int)+s[at+1] as int}
spec fn be32(s:Seq<u8>,at:int)->int {65536*be16(s,at)+be16(s,at+2)}

#[inline(always)]
fn get16(s:&[u8],at:usize)->(r:Option<u16>)
    ensures r.is_some()==(at as int+2<=s.len()), r.is_some() ==> r.unwrap() as int==be16(s@,at as int)
{
    if s.len()<2 || at>s.len()-2 {return None;}
    match (s.get(at),s.get(at+1)) {
        (Some(&a),Some(&b))=>Some(decode16(a,b) as u16),
        _=>None,
    }
}
#[inline(always)]
fn get32(s:&[u8],at:usize)->(r:Option<u32>)
    ensures r.is_some()==(at as int+4<=s.len()), r.is_some() ==> r.unwrap() as int==be32(s@,at as int)
{
    if s.len()<4 || at>s.len()-4 {return None;}
    match (s.get(at),s.get(at+1),s.get(at+2),s.get(at+3)) {
        (Some(&a),Some(&b),Some(&c),Some(&d))=>Some(decode32(a,b,c,d)),
        _=>None,
    }
}

/// One step of musl's ns_skiprr: a name, type and class, and in the sections
/// after the questions also the lifetime, the length and the data.
spec fn one(s:Seq<u8>,at:int,question:bool)->Option<int> {
    match wire_names::name_end(s,at) {
        None=>None,
        Some(name)=>
            if question {if name+4<=s.len() {Some(name+4)} else {None}}
            else if name+10>s.len() {None}
            else if name+10+be16(s,name+8)>s.len() {None}
            else {Some(name+10+be16(s,name+8))},
    }
}
spec fn skipped(s:Seq<u8>,at:int,question:bool,count:nat)->Option<int>
    decreases count
{
    if count==0 {Some(at)} else {
        match one(s,at,question) {None=>None,Some(next)=>skipped(s,next,question,(count-1) as nat)}
    }
}

/// The end of `count` records from `start`. Any position and count are allowed.
#[allow(clippy::question_mark)]
fn skip(s:&[u8],start:usize,question:bool,count:u32)->(r:Option<usize>)
    ensures match r {
        Some(end)=>skipped(s@,start as int,question,count as nat)==Some(end as int)
            && (count>0 ==> start<end<=s.len()),
        None=>skipped(s@,start as int,question,count as nat).is_none(),
    }
{
    let mut at=start;
    let mut i=0u32;
    while i<count
        invariant i<=count, i>0 ==> start<at<=s.len(), i==0 ==> at==start,
            skipped(s@,at as int,question,(count-i) as nat)==skipped(s@,start as int,question,count as nat),
        decreases count-i
    {
        let Some(name)=wire_names::skip(s,at) else {return None;};
        let Some(data)=record_start(name,question,s.len()) else {return None;};
        if question {at=data;} else {
            let Some(length)=get16(s,data-2) else {return None;};
            let Some(end)=next_record(data,length,s.len()) else {return None;};
            at=end;
        }
        i+=1;
    }
    Some(at)
}

struct Header {id:u16,flags:u16,counts:[u16;4]}
fn header(s:&[u8])->(r:Option<Header>)
    ensures r.is_some()==(s.len()>=12), r.is_some() ==> {
        let h=r.unwrap();
        &&& h.id as int==be16(s@,0) && h.flags as int==be16(s@,2)
        &&& forall|i:int|0<=i<4 ==> #[trigger] h.counts[i] as int==be16(s@,4+2*i)
    }
{
    match (get16(s,0),get16(s,2),get16(s,4),get16(s,6),get16(s,8),get16(s,10)) {
        (Some(id),Some(flags),Some(a),Some(b),Some(c),Some(d))=>Some(Header{id,flags,counts:[a,b,c,d]}),
        _=>None,
    }
}

/// Start of section i after the header; None if an earlier one is malformed.
spec fn section(s:Seq<u8>,counts:Seq<u16>,i:nat)->Option<int>
    decreases i
{
    if i==0 {Some(12)} else {
        match section(s,counts,(i-1) as nat) {
            None=>None,
            Some(at)=>skipped(s,at,i==1,counts[i-1] as nat),
        }
    }
}
/// Where the sections start, how many starts are known, and whether the
/// sections are well formed and fill the message.
struct Layout {starts:[usize;4],known:usize,complete:bool}
fn layout(s:&[u8],counts:[u16;4])->(r:Layout)
    ensures 0<r.known<=4,
        s.len()>=12 ==> forall|i:int|0<=i<r.known ==> #[trigger] r.starts[i]<=s.len(),
        forall|i:int|0<=i<r.known ==> section(s@,counts@,i as nat)==Some(#[trigger] r.starts[i] as int),
        r.known<4 ==> section(s@,counts@,r.known as nat).is_none(),
        r.complete==(section(s@,counts@,4)==Some(s.len() as int))
{
    let mut starts=[0usize;4];
    let mut at=12usize;
    let mut i=0usize;
    while i<4
        invariant i<=4, s.len()>=12 ==> at<=s.len(),
            section(s@,counts@,i as nat)==Some(at as int),
            s.len()>=12 ==> forall|j:int|0<=j<i ==> #[trigger] starts[j]<=s.len(),
            forall|j:int|0<=j<i ==> section(s@,counts@,j as nat)==Some(#[trigger] starts[j] as int),
        decreases 4-i
    {
        starts[i]=at;
        let Some(next)=skip(s,at,i==0,counts[i] as u32) else {
            proof {
                assert(section(s@,counts@,(i+1) as nat).is_none());
                reveal_with_fuel(section,5);
            }
            return Layout{starts,known:i+1,complete:false};
        };
        at=next;
        i+=1;
    }
    Layout{starts,known:4,complete:at==s.len()}
}

/// Type and class behind a name, and the position after them.
struct Kind {kind:u16,class:u16,next:usize}
#[allow(clippy::question_mark)]
fn kind(s:&[u8],name:usize)->(r:Option<Kind>)
    ensures r.is_some()==(name as int+4<=s.len()), r.is_some() ==> {
        let k=r.unwrap();
        &&& k.kind as int==be16(s@,name as int) && k.class as int==be16(s@,name as int+2)
        &&& k.next as int==name as int+4
    }
{
    let Some(next)=record_start(name,true,s.len()) else {return None;};
    match (get16(s,name),get16(s,next-2)) {
        (Some(kind),Some(class))=>Some(Kind{kind,class,next}),
        _=>None,
    }
}
/// Lifetime, length and data behind the type and class. `next` is None if the
/// data does not end in the message.
struct Tail {ttl:u32,length:u16,data:usize,next:Option<usize>}
#[allow(clippy::question_mark)]
fn tail(s:&[u8],at:usize)->(r:Option<Tail>)
    ensures r.is_some()==(at as int+6<=s.len()), r.is_some() ==> {
        let t=r.unwrap();
        &&& t.ttl as int==be32(s@,at as int) && t.length as int==be16(s@,at as int+4)
        &&& t.data as int==at as int+6 && t.data<=s.len()
        &&& match t.next {
            Some(n)=>n as int==t.data as int+t.length && n<=s.len(),
            None=>t.data as int+t.length>s.len(),
        }
    }
{
    let Some(data)=advance(at,6,s.len()) else {return None;};
    match (get32(s,at),get16(s,data-2)) {
        (Some(ttl),Some(length))=>Some(Tail{ttl,length,data,next:next_record(data,length,s.len())}),
        _=>None,
    }
}
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.rel.ro._ns_flagdata")]
pub static _ns_flagdata: [Flag; 16] = flags();

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
fn fail(code: i32) -> i32 {
    // SAFETY: the runtime owns an errno slot for every thread.
    unsafe { __errno_location().write(code) };
    -1
}
const SIZE: i32 = 90;
const INDEX: i32 = 19;

/// Every count is allowed: a negative one never ends before the message does.
///
/// # Safety
/// If end is after ptr, the bytes from ptr up to end are initialized, readable
/// and not written during the call. Otherwise nothing is read. Like the
/// reference, the result is narrowed to int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_skiprr(
    ptr: *const u8,
    end: *const u8,
    section: i32,
    count: i32,
) -> i32 {
    // SAFETY: the contract of this function is that of `message`.
    let s = unsafe { message(ptr, end) };
    match skip(s, 0, section == 0, count.cast_unsigned()) {
        Some(at) => at as i32,
        None => fail(SIZE),
    }
}

/// # Safety
/// If length is positive, msg supplies that many initialized, readable bytes
/// that nobody writes while the handle is in use. handle is writable for one
/// ns_msg, which need not be initialized and is disjoint from the message.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_initparse(msg: *const u8, length: i32, handle: *mut Msg) -> i32 {
    // For a negative length this is only an address; nothing uses it.
    let end = msg.wrapping_offset(length as isize);
    // SAFETY: handle is writable; no reference to it is formed.
    unsafe {
        (&raw mut (*handle).begin).write(msg);
        (&raw mut (*handle).end).write(end);
    }
    // SAFETY: `end` is after msg only if length is positive, and then the
    // contract supplies the bytes between them.
    let s = unsafe { message(msg, end) };
    let Some(head) = header(s) else {
        return fail(SIZE);
    };
    let plan = layout(s, head.counts);
    // SAFETY: handle is writable.
    unsafe {
        (&raw mut (*handle).id).write(head.id);
        (&raw mut (*handle).flags).write(head.flags);
        (&raw mut (*handle).counts).write(head.counts);
    }
    // Like the reference, set the sections up to the malformed one.
    for (i, (at, count)) in plan
        .starts
        .iter()
        .zip(head.counts)
        .take(plan.known)
        .enumerate()
    {
        let start = if count == 0 {
            null()
        } else {
            msg.wrapping_add(*at)
        };
        // SAFETY: i is below 4, the length of both arrays.
        unsafe {
            (&raw mut (*handle).sections)
                .cast::<*const u8>()
                .add(i)
                .write(start);
        }
    }
    if !plan.complete {
        return fail(SIZE);
    }
    // SAFETY: handle is writable.
    unsafe {
        (&raw mut (*handle).section).write(4);
        (&raw mut (*handle).record).write(-1);
        (&raw mut (*handle).cursor).write(null());
    }
    0
}

/// Any section and index are allowed. The positions in the handle are checked
/// again: one outside the message is an error, not an access.
///
/// # Safety
/// handle is an ns_msg that ns_initparse accepted, disjoint from the message,
/// which is still readable and unchanged. rr is writable for one ns_rr, which
/// need not be initialized, disjoint from both.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_parserr(
    handle: *mut Msg,
    section: i32,
    requested: i32,
    rr: *mut Record,
) -> i32 {
    // SAFETY: handle is initialized and nothing else uses it during the call.
    let h = unsafe { &mut *handle };
    let place = usize::try_from(section).unwrap_or(4);
    let (Some(&start), Some(&count)) = (h.sections.get(place), h.counts.get(place)) else {
        return fail(INDEX);
    };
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
    let begin = h.begin;
    // SAFETY: ns_initparse stored the ends of the message.
    let s = unsafe { message(begin, h.end) };
    let mut at = h.cursor.addr().wrapping_sub(begin.addr());
    if target > h.record {
        let Some(next) = skip(s, at, section == 0, target.abs_diff(h.record)) else {
            return fail(SIZE);
        };
        at = next;
        h.record = target;
        h.cursor = begin.wrapping_add(at);
    }
    // SAFETY: rr is writable, so its name is for 1025 bytes.
    let name = unsafe { wire_names::expand(s, at, (&raw mut (*rr).name).cast(), 1025) };
    let Some((name, _)) = name else {
        return fail(SIZE);
    };
    h.cursor = begin.wrapping_add(name);
    let Some(k) = kind(s, name) else {
        return fail(SIZE);
    };
    h.cursor = begin.wrapping_add(k.next);
    // SAFETY: rr is writable; no reference to it is formed.
    unsafe {
        (&raw mut (*rr).kind).write(k.kind);
        (&raw mut (*rr).class).write(k.class);
    }
    if section == 0 {
        // SAFETY: rr is writable.
        unsafe {
            (&raw mut (*rr).ttl).write(0);
            (&raw mut (*rr).rdlength).write(0);
            (&raw mut (*rr).rdata).write(null());
        }
    } else {
        let Some(t) = tail(s, k.next) else {
            return fail(SIZE);
        };
        h.cursor = begin.wrapping_add(t.data);
        // SAFETY: rr is writable.
        unsafe {
            (&raw mut (*rr).ttl).write(t.ttl);
            (&raw mut (*rr).rdlength).write(t.length);
        }
        let Some(next) = t.next else {
            return fail(SIZE);
        };
        // SAFETY: rr is writable.
        unsafe { (&raw mut (*rr).rdata).write(h.cursor) };
        h.cursor = begin.wrapping_add(next);
    }
    h.record = following_index(target);
    0
}
