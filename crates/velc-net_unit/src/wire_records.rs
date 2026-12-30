//! Local byte-buffer questions and resource records. No network or resolver.
use super::wire::{decode16, decode32};
#[cfg(verus_keep_ghost)]
use super::wire_names::span;
use super::{
    caller::Room,
    wire_names::{self, message, usable},
};
use core::{mem::MaybeUninit, ptr::null};
use vstd::prelude::*;

/// The memory of a handle that has no values yet.
#[repr(C)]
struct Blank {
    begin: MaybeUninit<*const u8>,
    end: MaybeUninit<*const u8>,
    id: MaybeUninit<u16>,
    flags: MaybeUninit<u16>,
    counts: MaybeUninit<[u16; 4]>,
    sections: [MaybeUninit<*const u8>; 4],
    section: MaybeUninit<i32>,
    record: MaybeUninit<i32>,
    cursor: MaybeUninit<*const u8>,
}

/// An `ns_rr`, which need not have values.
#[repr(C)]
pub struct Record {
    name: [MaybeUninit<u8>; 1025],
    kind: MaybeUninit<u16>,
    class: MaybeUninit<u16>,
    ttl: MaybeUninit<u32>,
    rdlength: MaybeUninit<u16>,
    rdata: MaybeUninit<*const u8>,
}

const _: () = assert!(
    core::mem::size_of::<Msg>() == 80
        && core::mem::offset_of!(Msg, sections) == 32
        && core::mem::offset_of!(Msg, cursor) == 72
        && core::mem::size_of::<Blank>() == 80
        && core::mem::offset_of!(Blank, sections) == 32
        && core::mem::offset_of!(Blank, section) == 64
        && core::mem::offset_of!(Blank, record) == 68
        && core::mem::offset_of!(Blank, cursor) == 72
        && core::mem::size_of::<Record>() == 1048
        && core::mem::offset_of!(Record, kind) == 1026
        && core::mem::offset_of!(Record, ttl) == 1032
        && core::mem::offset_of!(Record, rdata) == 1040
);

verus! {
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

/// The byte at position `k` of the message, or its end.
#[inline(always)]
fn spot(begin:*const u8,k:usize)->(r:*const u8)
    requires begin@.addr+k<=usize::MAX,
    ensures r@.addr==begin@.addr+k,r@.provenance==begin@.provenance,
{begin.with_addr(begin.addr()+k)}

#[inline(always)]
fn publish_sections(sections: &mut [MaybeUninit<*const u8>; 4], begin: *const u8,
    counts: [u16; 4], plan: Layout)
    requires plan.known <= 4,
    ensures forall|i: int| 0 <= i < 4 ==> (#[trigger] final(sections)[i]).as_option() ==
        if i >= plan.known { old(sections)[i].as_option() }
        else if counts[i] == 0 { Some(null::<u8>()) }
        else { Some(begin.with_addr((begin@.addr as usize).wrapping_add(plan.starts[i]))) },
{
    let mut i = 0;
    while i < plan.known
        invariant i <= plan.known <= 4,
            forall|j: int| 0 <= j < 4 ==> (#[trigger] sections[j]).as_option() ==
                if j >= i { old(sections)[j].as_option() }
                else if counts[j] == 0 { Some(null::<u8>()) }
                else { Some(begin.with_addr((begin@.addr as usize).wrapping_add(plan.starts[j]))) },
        decreases plan.known - i,
    {
        let at = if counts[i] == 0 { null() }
            else { begin.with_addr(begin.addr().wrapping_add(plan.starts[i])) };
        sections[i] = MaybeUninit::new(at);
        i += 1;
    }
}

/// Whether `at` points into the message of this handle, or to its end.
spec fn belongs(h:Msg,at:*const u8)->bool {
    &&& at@.provenance==h.begin@.provenance
    &&& h.begin@.addr<=at@.addr<=h.begin@.addr+span(h.begin,h.end)
}

/// What was read of a record. The parts after a malformed one are missing.
struct Parsed {
    kind:Option<(u16,u16)>,
    tail:Option<(u32,u16)>,
    data:Option<*const u8>,
    code:i32,
}

/// musl's ns_parserr. The handle keeps the place that was reached, also after an
/// error.
#[inline(always)]
fn parse(s:&[u8],h:&mut Msg,section:i32,requested:i32,name:Room<'_,u8>)->(r:Parsed)
    requires s.len()==span(old(h).begin,old(h).end),name.all().len()<=254,
    ensures
        final(h).begin==old(h).begin,final(h).end==old(h).end,
        final(h).id==old(h).id,final(h).flags==old(h).flags,
        final(h).counts==old(h).counts,final(h).sections==old(h).sections,
        final(h).cursor==old(h).cursor
            || belongs(*final(h),final(h).cursor)
            || exists|i:int|0<=i<4 && final(h).cursor==#[trigger] old(h).sections[i],
        r.code==0 ==> r.kind.is_some() && r.tail.is_some() && r.data.is_some()
            && belongs(*final(h),final(h).cursor),
        r.data.is_some() ==> {
            let (data,length)=(r.data.unwrap(),r.tail.unwrap().1);
            &&& r.tail.is_some()
            &&& if section==0 {data@.addr==0 && length==0} else {
                belongs(*final(h),data)
                && data@.addr+length<=h_end(*final(h))
            }
        },
{
    let mut r=Parsed{kind:None,tail:None,data:None,code:INDEX};
    if section<0 || section>=4 {return r;}
    let place=section as usize;
    let start=h.sections[place];
    let count=h.counts[place];
    if section!=h.section {
        h.section=section;
        h.record=0;
        h.cursor=start;
    }
    let Some(target)=choose_index(section,requested,h.record,count) else {return r;};
    if target<h.record {
        h.record=0;
        h.cursor=start;
    }
    r.code=SIZE;
    let begin=h.begin;
    let mut at=h.cursor.addr().wrapping_sub(begin.addr());
    if target>h.record {
        let Some(next)=skip(s,at,section==0,(target as i64-h.record as i64) as u32) else {return r;};
        at=next;
        h.record=target;
        h.cursor=spot(begin,at);
    }
    let Some((after,_))=wire_names::expand(s,at,name) else {return r;};
    h.cursor=spot(begin,after);
    let Some(k)=kind(s,after) else {return r;};
    h.cursor=spot(begin,k.next);
    r.kind=Some((k.kind,k.class));
    if section==0 {
        r.tail=Some((0,0));
        r.data=Some(null());
    } else {
        let Some(t)=tail(s,k.next) else {return r;};
        h.cursor=spot(begin,t.data);
        r.tail=Some((t.ttl,t.length));
        let Some(next)=t.next else {return r;};
        r.data=Some(h.cursor);
        h.cursor=spot(begin,next);
    }
    h.record=following_index(target);
    r.code=0;
    r
}
spec fn h_end(h:Msg)->int {h.begin@.addr+span(h.begin,h.end)}
const SIZE:i32=90;
const INDEX:i32=19;
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".data.rel.ro._ns_flagdata")]
pub static _ns_flagdata: [Flag; 16] = flags();

fn fail(code: i32) -> i32 {
    super::sockets::errno(code) as i32
}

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
    // SAFETY: handle is writable, and its fields may have no value.
    let h = unsafe { &mut *handle.cast::<Blank>() };
    h.begin.write(msg);
    h.end.write(end);
    // SAFETY: `end` is after msg only if length is positive, and then the
    // contract supplies the bytes between them.
    let s = unsafe { message(msg, end) };
    let Some(head) = header(s) else {
        return fail(SIZE);
    };
    let plan = layout(s, head.counts);
    h.id.write(head.id);
    h.flags.write(head.flags);
    h.counts.write(head.counts);
    // Like the reference, set the sections up to the malformed one.
    let complete = plan.complete;
    publish_sections(&mut h.sections, msg, head.counts, plan);
    if !complete {
        return fail(SIZE);
    }
    h.section.write(4);
    h.record.write(-1);
    h.cursor.write(null());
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
    // SAFETY: rr is writable, and its fields may have no value.
    let out = unsafe { &mut *rr };
    // SAFETY: ns_initparse stored the ends of the message.
    let s = unsafe { message(h.begin, h.end) };
    // SAFETY: the name has 1025 bytes.
    let name = unsafe { Room::new(out.name.as_mut_ptr().cast(), usable(1025)) };
    let r = parse(s, h, section, requested, name);
    if let Some((kind, class)) = r.kind {
        out.kind.write(kind);
        out.class.write(class);
    }
    if let Some((ttl, length)) = r.tail {
        out.ttl.write(ttl);
        out.rdlength.write(length);
    }
    if let Some(data) = r.data {
        out.rdata.write(data);
    }
    if r.code == 0 { 0 } else { fail(r.code) }
}
