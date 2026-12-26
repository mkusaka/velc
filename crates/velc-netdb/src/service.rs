#[cfg(verus_keep_ghost)]
use super::local::{ended, sound};
use super::{
    Port, append_num,
    caller::{self, Room, Text, at, at_mut, extent, tail},
    local::services,
};
use core::{ffi::c_char, mem::MaybeUninit, ptr};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;

const EINVAL: i32 = 22;

unsafe extern "C" {
    fn strtoul(s: *const c_char, end: *mut *mut c_char, base: i32) -> u64;
    fn strtol(s: *const c_char, end: *mut *mut c_char, base: i32) -> i64;
}

/// `struct servent` of a C caller, which need not have values.
#[repr(C)]
pub struct ServEnt {
    name: MaybeUninit<*mut u8>,
    aliases: MaybeUninit<*mut *mut u8>,
    port: MaybeUninit<i32>,
    proto: MaybeUninit<*const u8>,
}
const _: () = assert!(
    core::mem::size_of::<ServEnt>() == 32
        && core::mem::offset_of!(ServEnt, port) == 16
        && core::mem::offset_of!(ServEnt, proto) == 24
);
struct Static<const N: usize> {
    out: ServEnt,
    buffer: [u64; N],
}
const fn blank() -> ServEnt {
    ServEnt {
        name: MaybeUninit::new(ptr::null_mut()),
        aliases: MaybeUninit::new(ptr::null_mut()),
        port: MaybeUninit::new(0),
        proto: MaybeUninit::new(ptr::null()),
    }
}
static mut NAME: Static<2> = Static {
    out: blank(),
    buffer: [0; 2],
};
static mut PORT: Static<4> = Static {
    out: blank(),
    buffer: [0; 4],
};

verus! {
const TCP:i32=6;
const UDP:i32=17;
fn buffer(addr:usize,n:usize,text:bool)->(r:Option<(usize,usize)>)
 ensures
    r.is_some() <==> n as int>=16+((8-addr as int%8)%8) +(if text {1int}else{0int}),
    r.is_some() ==> r.unwrap().0 as int==(8-addr as int%8)%8 && (addr as int+r.unwrap().0 as int)%8==0 &&
        r.unwrap().0 as int+16+r.unwrap().1 as int==n as int
{
    let rem=addr%8;
    let pad=if rem==0 {0}else{8-rem};
    proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod(addr as int,8);}
    assert((addr as int+pad as int)%8==0) by(nonlinear_arith)
        requires rem as int==addr as int%8, addr as int==(addr as int/8)*8+rem as int,
            0<=rem<8, pad as int==if rem==0 {0int}else{8-rem as int};
    assert(pad as int==(8-addr as int%8)%8) by(nonlinear_arith)
        requires rem as int==addr as int%8, 0<=rem<8, pad as int==if rem==0 {0int}else{8-rem as int};
    let used=pad+16;
    if n<used || (text && n==used){None}else{Some((pad,n-used))}
}
fn fits(bytes:usize,avail:usize)->(ok:bool)
 ensures ok <==> bytes as int+1<=avail
{bytes<avail}
fn swap(n:u16)->(r:u16)
 ensures r as int==(n as int%256)*256+n as int/256
{
    let lo=n%256;
    let hi=n/256;
    assert(hi<=255 && lo<=255);
    lo*256+hi
}
fn port_next(status:i32)->(r:bool)
 ensures r <==> status!=0
{status!=0}
fn open_name_errno(r:i32)->(e:i32)
 ensures e==if r==2 || r==20 || r==13 {2i32}else{12i32}
{if r==2 || r==20 || r==13 {2}else{12}}
spec fn ascii_space(b:u8)->bool
{ b==32 || 9<=b<=13 }
#[allow(clippy::manual_range_contains)]
fn space(b:u8)->(r:bool)
    ensures r==ascii_space(b)
{ b==b' ' || (b>=9 && b<=13) }

spec fn token(h:Seq<u8>,s:Seq<u8>,at:int)->bool {
    &&& 0<=at && at+s.len()<=h.len()
    &&& at==0 || ascii_space(h[at-1])
    &&& at+s.len()==h.len() || ascii_space(h[at+s.len()])
    &&& h.subrange(at,at+s.len())==s
}
fn at_token(h:&[u8],s:&[u8],at:usize)->(r:bool)
    requires at<=h.len(),s.len()<=h.len()-at
    ensures r==token(h@,s@,at as int)
{
    if at>h.len() || s.len()>h.len()-at {return false;}
    let end=at+s.len();
    if at!=0 {
        let prev=at-1;
        if prev>=h.len() || !space(h[prev]) {return false;}
    }
    if end<h.len() && !space(h[end]) {return false;}
    let mut i=0usize;
    while i<s.len()
        invariant i<=s.len(),end==at+s.len(),end<=h.len(),
            forall|j:int| 0<=j<i ==> #[trigger] s@[j]==h@[at as int+j]
        decreases s.len()-i
    {
        let j=at+i;
        if j>=h.len(){return false;}
        if h[j]!=s[i] {
            assert(h@.subrange(at as int,end as int)[i as int]!=s@[i as int]);
            return false;
        }
        i+=1;
    }
    assert(h@.subrange(at as int,end as int) =~= s@);
    true
}
#[allow(clippy::len_zero)]
fn has_name(h:&[u8],s:&[u8])->(r:bool)
    ensures r == (s.len()!=0 && exists|at:int| #[trigger] token(h@,s@,at))
{
    if s.len()==0 || s.len()>h.len(){return false}
    let limit=h.len()-s.len();
    let mut at=0usize;
    while at<=limit
        invariant limit==h.len()-s.len(),s.len()!=0,
            at<=limit+1,
            forall|k:int| 0<=k<at ==> !#[trigger] token(h@,s@,k)
        decreases limit+1-at
    {
        if at_token(h,s,at) {return true}
        at+=1;
    }
    assert(forall|k:int| k<0 || k>limit ==> !#[trigger] token(h@,s@,k));
    false
}
}

/// The protocol, or 0 for none.
fn proto(p: *const c_char) -> Option<i32> {
    if p.is_null() {
        return Some(0);
    }
    // SAFETY: a C string of the caller.
    match unsafe { Text::bytes(p.cast()) }.slice() {
        b"tcp" => Some(TCP),
        b"udp" => Some(UDP),
        _ => None,
    }
}

verus! {
/// `strtoul`: the number, and the address behind it.
#[verifier::external_body]
#[inline(always)]
fn unsigned(text:&Text<'_,u8>)->(r:(u64,usize))
    ensures text.start()<=r.1<=text.start()+text.rest().len(),
{
    let mut end=ptr::null_mut();
    // SAFETY: a string that ends, and a live place for the end.
    let value=unsafe {strtoul(text.place().cast(),&mut end,10)};
    (value,end.addr())
}

/// The number at the start of a string, and whether nothing is behind it.
pub(super) fn number(text:&Text<'_,u8>)->(u64,bool) {
    let (value,end)=unsigned(text);
    (value,*text.beyond(end).peek()==0)
}

/// The number from `from` on, before the zero at `zero`, and the place behind it.
#[inline(always)]
fn decimal(line:&[u8;128],from:usize,Ghost(zero):Ghost<int>)->(r:(u64,usize))
    requires from<=zero<128,line@[zero]==0,
    ensures from<=r.1<=zero,
{
    let text=caller::ended(tail(line,from),Ghost(zero-from));
    let (value,end)=unsigned(&text);
    (value,from+(end-text.pointer().addr()))
}

/// Ends the record before a comment, and gives its length.
fn clean(line:&mut [u8;128])->(r:usize)
    requires ended(old(line)@),
    ensures r<128,final(line)@[r as int]==0,
{
    let ghost end=choose|k:int|0<=k<128 && old(line)@[k]==0;
    let mut i=0usize;
    loop
        invariant line@==old(line)@,0<=end<128,old(line)@[end]==0,i<=end,
        decreases end-i
    {
        let b= *at(line,i);
        if b==0 {return i;}
        if b==b'#' {
            *at_mut(line,i)=b'\n';
            *at_mut(line,i+1)=0;
            return i+1;
        }
        i+=1;
    }
}

/// The length of the name, the port and the protocol of a record.
fn field(line:&[u8;128],limit:usize)->(r:Option<(usize,u16,i32)>)
    requires limit<128,line@[limit as int]==0,
    ensures r.is_some() ==> r.unwrap().0<limit,
{
    let mut word=0;
    loop
        invariant word<=limit<128,
        ensures word<limit,
        decreases limit-word
    {
        if word==limit {return None;}
        if space(*at(line,word)) {break;}
        word+=1;
    }
    let (port,stop)=decimal(line,word,Ghost(limit as int));
    if port>65535 || stop==word || stop>124 {return None;}
    if *at(line,stop)!=b'/' || *at(line,stop+3)!=b'p' {return None;}
    let (a,b)=(*at(line,stop+1),*at(line,stop+2));
    let proto=if a==b't' && b==b'c' {TCP} else if a==b'u' && b==b'd' {UDP} else {return None;};
    Some((word,port as u16,proto))
}

/// Collect up to two entries of the service `key`. A `want` of zero admits both
/// protocols. The error is the errno of the failed open.
#[verifier::exec_allows_no_decreases_clause]
pub(super) fn by_name(key:&[u8],want:i32,out:&mut [Port;2])->(r:Result<usize,i32>)
    ensures r.is_ok() ==> r.unwrap()<=2,
{
    let mut table=match services() {Ok(t)=>t,Err(e)=>{return Err(e);}};
    let mut line=[0u8;128];
    let mut found=0usize;
    while found<2 && table.next(&mut line)
        invariant sound(table),found<=2,
    {
        let len=clean(&mut line);
        let Some(text)=line.get(..len) else {break;};
        if !has_name(text,key) {continue;}
        if let Some((_,port,wire))=field(&line,len) {
            if want==0 || want==wire {
                *at_mut(out,found)=Port{ty:if wire==TCP {1} else {2},proto:wire,n:port};
                found+=1;
            }
        }
    }
    table.close();
    Ok(found)
}

/// Length of the name of a service, or zero if there is none.
#[verifier::exec_allows_no_decreases_clause]
pub(super) fn by_port(host:u16,want:i32,dst:&mut [u8;32])->(r:usize)
    ensures r<32,
{
    let Ok(mut table)=services() else {return 0;};
    let mut line=[0u8;128];
    let mut len=0usize;
    while len==0 && table.next(&mut line)
        invariant sound(table),len<32,
    {
        let n=clean(&mut line);
        if let Some((word,port,wire))=field(&line,n) {
            if host==port && wire==want && word<32 {
                let mut i=0usize;
                while i<word
                    invariant i<=word<32,
                    decreases word-i
                {
                    *at_mut(dst,i)= *at(&line,i);
                    i+=1;
                }
                len=word;
                if word==0 {break;}
            }
        }
    }
    table.close();
    len
}

/// The list of aliases at the start of the buffer, with the name as its only
/// entry, and the space behind it.
#[inline(always)]
fn alias_list<'a>(buf:Room<'a,u8>,text:bool)->(r:Option<(Room<'a,*mut u8>,Room<'a,u8>)>)
    ensures
        r.is_some()==(buf.all().len()>=16+(8-buf.start()%8)%8+if text {1int} else {0int}),
        r.is_some() ==> {
            let (list,name)=r.unwrap();
            &&& list.all().len()==2 && list.start()%8==0 && list.start()==buf.start()+(8-buf.start()%8)%8
            &&& name.start()==list.start()+16 && name.start()+name.all().len()==buf.start()+buf.all().len()
            &&& text ==> name.all().len()>0
        },
{
    broadcast use vstd::layout::layout_of_primitives;
    assert(super::caller::width::<u8>()==1);
    let Some((from,_))=buffer(buf.addr(),buf.len(),text) else {return None;};
    let (_,rest)=buf.split(from);
    assert(from*super::caller::width::<u8>()==from);
    assert(rest.start()==buf.start()+from);
    let (list,name)=rest.split(16);
    assert(list.start()%8==0);
    Some((list.pointers(),name))
}

#[inline(always)]
fn publish(mut list:Room<'_,*mut u8>,name:*mut u8)->(r:*mut *mut u8)
    requires list.all().len()==2,
    ensures r@.addr==list.start(),
{
    list.set(0,name);
    list.set(1,ptr::null_mut());
    list.spot(0)
}

/// `strtol` of a name.
#[verifier::external_body]
#[inline(always)]
fn signed(name:&Room<'_,u8>,Ghost(zero):Ghost<int>)->i64
    requires 0<=zero<name.all().len(),name.all()[zero]==MemContents::Init(0u8),
        forall|i:int|0<=i<zero ==> #[trigger] name.all()[i]!=MemContents::<u8>::Uninit,
{
    // SAFETY: a string that ends in the room.
    unsafe {strtol(name.spot(0).cast(),ptr::null_mut(),10)}
}

/// Stores the name of the service, or its number, at the start of the room.
fn name_port(mut name:Room<'_,u8>,host:u16,want:i32)->(r:i32)
    ensures r==0 || r==ERANGE || r==ENOENT,
{
    // musl keeps the space in an int.
    let space=(name.len() as u32) as usize;
    let mut temp=[0u8;32];
    let len=match by_port(host,want,&mut temp) {
        0=>match append_num(&mut temp,0,host as u32) {Some(n)=>n,None=>0},
        n=>n,
    };
    if !fits(len,space) {return ERANGE;}
    let Some(s)=temp.get(..len) else {return ERANGE;};
    name.copy(s);
    name.set(len,0);
    if signed(&name,Ghost(len as int))==host as i64 {ENOENT} else {0}
}
const ENOENT:i32=2;
const ERANGE:i32=34;
}

/// # Safety
/// The C reentrant lookup contract applies: valid NUL-terminated input
/// strings and nonoverlapping result, result-pointer and buffer storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getservbyname_r(
    name: *const c_char,
    protocol: *const c_char,
    out: *mut ServEnt,
    buf: *mut c_char,
    n: usize,
    res: *mut *mut ServEnt,
) -> i32 {
    // SAFETY: caller contract.
    let text = unsafe {
        res.write(ptr::null_mut());
        Text::bytes(name.cast())
    };
    if number(&text).1 {
        return ENOENT;
    }
    // SAFETY: caller contract.
    let Some((list, _)) = alias_list(unsafe { Room::new(buf.cast(), extent(n)) }, false) else {
        return ERANGE;
    };
    let Some(want) = proto(protocol) else {
        return EINVAL;
    };
    let mut ports = [Port::NONE; 2];
    let found = match by_name(text.slice(), want, &mut ports) {
        Ok(n) => n,
        Err(e) => return open_name_errno(e),
    };
    let [
        Port {
            n: port,
            proto: wire,
            ..
        },
        _,
    ] = ports;
    if found == 0 {
        return ENOENT;
    }
    let proto = if wire == TCP { c"tcp" } else { c"udp" };
    let name = name.cast_mut().cast();
    // SAFETY: caller contract; the members need not have values.
    let entry = unsafe { &mut *out };
    entry.name.write(name);
    entry.aliases.write(publish(list, name));
    entry.port.write(swap(port) as i32);
    entry.proto.write(proto.as_ptr().cast());
    // SAFETY: caller contract.
    unsafe { res.write(out) };
    0
}

/// # Safety
/// As for `getservbyport_r`.
unsafe fn port_once(
    port: i32,
    protocol: *const c_char,
    out: *mut ServEnt,
    buf: *mut c_char,
    n: usize,
    res: *mut *mut ServEnt,
) -> i32 {
    // SAFETY: caller contract.
    let buf = unsafe {
        res.write(ptr::null_mut());
        Room::new(buf.cast(), extent(n))
    };
    let Some((list, name)) = alias_list(buf, true) else {
        return ERANGE;
    };
    let Some(want) = proto(protocol) else {
        return EINVAL;
    };
    // SAFETY: caller contract; the members need not have values.
    let entry = unsafe { &mut *out };
    entry.name.write(name.spot(0));
    entry.aliases.write(publish(list, name.spot(0)));
    entry.port.write(port);
    entry.proto.write(protocol.cast());
    let status = name_port(name, swap(port as u16), want);
    if status == 0 {
        // SAFETY: caller contract.
        unsafe { res.write(out) };
    }
    status
}
/// # Safety
/// The C reentrant lookup contract applies, including accessible disjoint
/// result and buffer fields. The input port is in native network byte order.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getservbyport_r(
    port: i32,
    protocol: *const c_char,
    out: *mut ServEnt,
    buf: *mut c_char,
    n: usize,
    res: *mut *mut ServEnt,
) -> i32 {
    // SAFETY: the same contract.
    unsafe {
        if !protocol.is_null() {
            return port_once(port, protocol, out, buf, n, res);
        }
        let status = port_once(port, c"tcp".as_ptr(), out, buf, n, res);
        if port_next(status) {
            port_once(port, c"udp".as_ptr(), out, buf, n, res)
        } else {
            status
        }
    }
}
/// # Safety
/// Name and optional protocol are readable C strings. Access to the borrowed
/// result for this non-reentrant interface is serialized by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getservbyname(
    name: *const c_char,
    protocol: *const c_char,
) -> *mut ServEnt {
    let p = &raw mut NAME;
    let mut res = ptr::null_mut();
    // SAFETY: the caller serializes the calls; the sizes are those of the statics.
    unsafe {
        getservbyname_r(
            name,
            protocol,
            &raw mut (*p).out,
            (&raw mut (*p).buffer).cast(),
            16,
            &mut res,
        );
    }
    res
}
/// # Safety
/// Optional protocol is a readable C string. Access to the borrowed result
/// for this non-reentrant interface is serialized by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getservbyport(port: i32, protocol: *const c_char) -> *mut ServEnt {
    let p = &raw mut PORT;
    let mut res = ptr::null_mut();
    // SAFETY: the caller serializes the calls; the sizes are those of the statics.
    unsafe {
        getservbyport_r(
            port,
            protocol,
            &raw mut (*p).out,
            (&raw mut (*p).buffer).cast(),
            32,
            &mut res,
        );
    }
    res
}
