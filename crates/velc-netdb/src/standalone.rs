#![no_std]
// Verus reasons over explicit branches and indices.
#![allow(
    clippy::assign_op_pattern,
    clippy::collapsible_if,
    clippy::manual_unwrap_or,
    clippy::manual_unwrap_or_default,
    clippy::question_mark,
    unused_braces
)]
#![deny(unsafe_op_in_unsafe_fn)]
//! Address, name and service lookup of the C interface. The resolver component
//! supplies names from literals, /etc/hosts and DNS; there is no NSS.
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
#[path = "../../velc-contract/src/files.rs"]
mod files;
#[path = "../../velc-regex/src/heap.rs"]
mod heap;
mod hostent;
mod local;
mod reference_empty;
mod res_state;
mod service;
#[path = "../../velc-mb/src/translate.rs"]
mod translate;
#[cfg(verus_keep_ghost)]
use caller::lendable;
use caller::{Room, Text, at, at_mut, bytes};
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
    sync::atomic::{AtomicUsize, Ordering},
};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
use vstd::raw_ptr::ptr_mut_write;
const ADDRCONFIG: i32 = 32;
const NUMERICSERV: i32 = 1024;
#[repr(C)]
struct Block {
    left: AtomicUsize,
    canon: [u8; 256],
    nodes: [Node; 0],
}
const _: () = assert!(
    core::mem::size_of::<Addrinfo>() == 48
        && core::mem::size_of::<Block>() == 264
        && core::mem::offset_of!(Block, canon) == 8
        && core::mem::offset_of!(Addrinfo, addr) == 24
        && core::mem::offset_of!(Addrinfo, next) == 40
        && core::mem::offset_of!(Node, entry) == 0
        && core::mem::offset_of!(Node, sock) == 48
        && core::mem::size_of::<Node>() == 88
        && cfg!(target_endian = "little")
        && core::mem::offset_of!(Block, nodes) == core::mem::size_of::<Block>()
);
unsafe extern "C" {
    fn free(p: *mut c_void);
    fn inet_ntop(af: i32, a: *const c_void, out: *mut c_char, n: u32) -> *const c_char;
    fn if_indextoname(index: u32, out: *mut c_char) -> *mut c_char;
    fn socket(family: i32, kind: i32, proto: i32) -> i32;
    fn connect(fd: i32, to: *const c_void, len: u32) -> i32;
    fn close(fd: i32) -> i32;
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
    fn __errno_location() -> *mut i32;
    /// The number of addresses, at least one, or a negative EAI code. `canon`
    /// receives the canonical name, empty for a null name.
    fn __velc_lookup_name(
        list: *mut [Addr; 48],
        canon: *mut [u8; 256],
        name: *const c_char,
        family: i32,
        flags: i32,
    ) -> i32;
    /// One if the hosts file or DNS names the address, otherwise zero.
    fn __velc_reverse_name(bytes: *const u8, family: i32, scope: u32, out: *mut [u8; 256]) -> i32;
}
core::arch::global_asm!(".hidden __velc_lookup_name, __velc_reverse_name");
const _: () = assert!(size_of::<Addr>() == 28);
verus! {
const FAMILY:i32=-6;
const SERVICE:i32=-8;
const SYSTEM:i32=-11;
const NONAME:i32=-2;
const NODATA:i32=-5;
const MEMORY:i32=-10;
const OVERFLOW:i32=-12;
const BADFLAGS:i32=-1;
const INET:i32=2;
const INET6:i32=10;
#[repr(C)]
pub struct Addrinfo {
    flags: i32,
    family: i32,
    socktype: i32,
    protocol: i32,
    addrlen: u32,
    addr: *mut Sock,
    canon: *mut u8,
    next: *mut Node,
}
#[repr(C, align(4))]
struct Sock([u8; 28]);
#[repr(C)]
struct Node {
    entry: Addrinfo,
    sock: Sock,
    block: *mut u8,
}
/// Address record of the resolver component.
#[repr(C)]
#[derive(Clone, Copy)]
struct Addr {
    family: i32,
    scope: u32,
    s: [u8; 16],
    key: i32,
}
#[derive(Clone, Copy)]
struct Port {
    ty: i32,
    proto: i32,
    n: u16,
}
// AI_ADDRCONFIG probes a family unless the request already excludes it.
fn probed(family:i32,candidate:i32)->(r:bool)
 requires candidate==2||candidate==10
 ensures r==(family!=12-candidate)
{family!=12-candidate}
// A family without a configured address leaves the other one. The flag tells
// that it was the only one requested.
fn narrowed(family:i32,missing:i32)->(r:(i32,bool))
 requires missing==2||missing==10
 ensures r.0==12-missing, r.1==(family==missing)
{(12-missing,family==missing)}
fn count(a:usize,p:usize)->(r:usize)
 requires 1<=a<=48,1<=p<=2
 ensures 1<=r<=96,r==a*p
{ assert(1<=a as int*p<=96) by(nonlinear_arith) requires 1<=a<=48,1<=p<=2; a*p }
fn allocation_size(base:usize, node:usize, count:usize)->(r:usize)
 requires base <= 1024, node <= 1024, count <= 96
 ensures r as int==base as int+node as int*count
{ assert(node as int*count<=98304) by(nonlinear_arith) requires node<=1024,count<=96; base+node*count }
// Address-major, service-minor index of the node written by getaddrinfo.
#[inline(always)]
fn addrinfo_slot(i:usize,p:usize,j:usize,_a:usize,_n:usize)->(r:usize)
 requires i<_a<=48, j<p<=2, _n as int==_a as int*p as int
 ensures r as int==i as int*p as int+j as int, r<_n<=96
{
 proof {
    if p==1 {
        assert(j==0 && _n==_a);
    } else {
        assert(p==2 && _n==_a*2);
    }
 }
 i*p+j
}
fn next_slot(i:usize,n:usize)->(r:Option<usize>)
 requires i<n<=96
 ensures r.is_some()==(i+1<n),r.is_some() ==> r.unwrap()==i+1
{if i+1<n{Some(i+1)}else{None}}
fn copyable(len:usize,cap:u32)->(r:bool)
 ensures r==(len<cap)
{len<cap as usize}

fn release_count(live:usize,segment:usize)->(r:Option<usize>)
 ensures r.is_some()==(1<=segment<=live<=96),
         r.is_some() ==> r.unwrap()+segment==live,
         r.is_some() ==> (r.unwrap()==0)==(segment==live)
{if segment==0||live>96||live<segment{None}else{Some(live-segment)}}
const fn family_size(af:i32)->(n:u32)
 ensures n==if af==2{16u32}else if af==10{28u32}else{0u32}
{if af==2{16}else if af==10{28}else{0}}
}
impl Port {
    const NONE: Self = Self {
        ty: 0,
        proto: 0,
        n: 0,
    };
}
impl Addr {
    const EMPTY: Self = Self {
        family: 0,
        scope: 0,
        s: [0; 16],
        key: 0,
    };
}
verus! {
#[verifier::external_body]
fn errno()->i32 {
    // SAFETY: the runtime owns an errno slot for every thread.
    unsafe {__errno_location().read()}
}
#[verifier::external_body]
fn set_errno(e:i32) {
    // SAFETY: as for `errno`.
    unsafe {__errno_location().write(e)}
}
/// The text before the terminator of a fixed buffer.
fn terminated(b:&[u8])->(r:&[u8])
    ensures b.len()>0 ==> r.len()<b.len(),
{
    let mut n=0;
    while n<b.len()
        invariant n<=b.len(),
        decreases b.len()-n
    {
        if *at(b,n)==0 {break;}
        n+=1;
    }
    // Without a zero there is no text.
    if n==b.len() {return &[];}
    match b.get(..n) {Some(s)=>s,None=>&[]}
}

/// The resolver. It fills the list and the name up to a zero.
#[verifier::external_body]
#[inline(always)]
fn look_up(list:&mut [Addr;48],canon:&mut [u8;256],name:*const u8,Ghost(text):Ghost<Option<&Text<'_,u8>>>,
    family:i32,flags:i32)->i32
    requires name@.addr==match text {Some(text)=>text.start(),None=>0},
{
    // SAFETY: arrays of the sizes that the resolver states, and a string that ends
    // or null.
    unsafe {__velc_lookup_name(list,canon,name.cast(),family,flags)}
}

/// Look up a name. The canonical name is its terminated prefix of `canon`.
fn names<'a>(name:Option<&Text<'_,u8>>,family:i32,flags:i32,list:&mut [Addr;48],canon:&'a mut [u8;256])
    ->(r:Result<(usize,&'a [u8]),i32>)
    ensures r.is_ok() ==> 1<=r.unwrap().0<=48 && r.unwrap().1.len()<=255,
{
    let from=match name {Some(text)=>text.pointer(),None=>ptr::null()};
    let n=look_up(list,canon,from,Ghost(name),family,flags);
    if n<0 {return Err(n);}
    let n=if n==0 {1} else if n>48 {48} else {n as usize};
    Ok((n,terminated(canon)))
}

/// The name of an address, from the hosts file or DNS.
#[verifier::external_body]
#[inline(always)]
fn reverse_name(ip:&[u8],family:i32,scope:u32,out:&mut [u8;256])->bool
    requires family==2 && ip.len()>=4 || family==10 && ip.len()>=16,
{
    // SAFETY: the bytes of an address of this family, and an array of 256 bytes.
    unsafe {__velc_reverse_name(ip.as_ptr(),family,scope,out)!=0}
}
/// The address as text.
#[verifier::external_body]
#[inline(always)]
fn write_address(ip:&[u8],family:i32,out:&mut [u8;256])
    requires family==2 && ip.len()>=4 || family==10 && ip.len()>=16,
{
    // SAFETY: the bytes of an address of this family, and an array of 256 bytes.
    unsafe {inet_ntop(family,ip.as_ptr().cast(),out.as_mut_ptr().cast(),256);}
}
/// The name of an interface.
#[verifier::external_body]
#[inline(always)]
fn interface(index:u32,out:&mut [u8;16])->bool {
    // SAFETY: the buffer has the IF_NAMESIZE bytes of the interface.
    unsafe {!if_indextoname(index,out.as_mut_ptr().cast()).is_null()}
}

/// The `sockaddr` of an address. Both targets are little-endian.
fn build_sock(a:Addr,p:Port)->Sock {
    let mut b=[0u8;28];
    let family=a.family as u32;
    b[0]=(family%256) as u8;
    b[1]=(family/256%256) as u8;
    b[2]=(p.n/256) as u8;
    b[3]=(p.n%256) as u8;
    let s=a.s;
    if a.family==INET {
        b[4]=s[0];b[5]=s[1];b[6]=s[2];b[7]=s[3];
    } else {
        let mut i=0usize;
        while i<16
            invariant i<=16,
            decreases 16-i
        {
            *at_mut(&mut b,8+i)= *at(&s,i);
            i+=1;
        }
        let c=a.scope;
        b[24]=(c%256) as u8;
        b[25]=(c/256%256) as u8;
        b[26]=(c/65536%256) as u8;
        b[27]=(c/16777216) as u8;
    }
    Sock(b)
}

/// The memory of one answer: the name, and one node for each address and port.
/// `block` is what `freeaddrinfo` gives back when all nodes are released.
struct Fresh<'a> {block:*mut u8,canon:Room<'a,u8>,nodes:Room<'a,Node>}

/// None without memory. The number of nodes that are not released is in front of
/// the name, where `Block` has it.
#[inline(always)]
fn allocate<'a>(n:usize)->(r:Option<Fresh<'a>>)
    requires 1<=n<=96,
    ensures r.is_some() ==> r.unwrap().canon.all().len()==256 && r.unwrap().nodes.all().len()==n,
{
    broadcast use {vstd::layout::layout_of_primitives,vstd::raw_ptr::group_raw_ptr_axioms,vstd::set_lib::range_set_properties};
    let size=allocation_size(264,size_of::<Node>(),n);
    let (block,Tracked(memory))=heap::obtain::<u8>(size);
    let from=block.addr();
    // No block ends at the last address.
    if from==0 || from>usize::MAX-size {return None;}
    let canon=block.with_addr(from+8);
    let nodes=block.with_addr(from+264) as *mut Node;
    vstd::layout::layout_for_type_is_valid::<usize>();
    heap::byte();
    proof {
        let align=heap::grain::<usize>();
        assert(align<=8) by {if align>8 {vstd::arithmetic::div_mod::lemma_small_mod(8,align as nat);}}
        heap::aligned(from as int,align);
    }
    let tracked (memory,_right)=memory.tracked_unwrap();
    let tracked (left,memory)=memory.split(Set::<int>::range(from as int,from+8));
    let tracked (text,memory)=memory.split(Set::<int>::range(from+8,from+264));
    let tracked mut left=left.into_typed::<usize>(from);
    ptr_mut_write(block as *mut usize,Tracked(&mut left),n);
    let tracked text=heap::elements::<u8>(text,canon,0,256);
    let tracked memory=heap::elements::<Node>(memory,nodes,0,n as int);
    Some(Fresh {block,canon:Room::of(canon,256,Tracked(text)),nodes:Room::of(nodes,n,Tracked(memory))})
}

/// Node `k` has values. Its address points into itself, and `next` to the node
/// behind it, or nowhere for the last one.
spec fn chained(nodes:Seq<MemContents<Node>>,start:int,k:int)->bool {
    let size=caller::width::<Node>();
    nodes[k].is_init() && {
        let e=nodes[k].value().entry;
        &&& e.addr@.addr==start+k*size+48
        &&& e.next@.addr==if k+1<nodes.len() {start+(k+1)*size} else {0}
    }
}

/// Fills all nodes, address by address, and gives the first one.
fn fill(fresh:Fresh<'_>,canon:&[u8],addrs:&[Addr;48],a:usize,ports:&[Port;2],p:usize)->(r:*mut Node)
    requires canon.len()<=255,1<=a<=48,1<=p<=2,fresh.canon.all().len()==256,fresh.nodes.all().len()==a*p,
    ensures r@.addr==fresh.nodes.start(),
{
    let block=fresh.block;
    let mut text=fresh.canon;
    let mut nodes=fresh.nodes;
    let n=count(a,p);
    let length=canon.len();
    text.copy(canon);
    text.set(length,0);
    let name=if length==0 {ptr::null_mut()} else {text.spot(0)};
    let ghost start=nodes.start();
    let mut i=0;
    while i<a
        invariant i<=a<=48,1<=p<=2,n==a*p,n<=96,nodes.all().len()==n,nodes.start()==start,
            forall|k:int|0<=k<i*p ==> #[trigger] chained(nodes.all(),start,k),
        decreases a-i
    {
        let mut j=0;
        while j<p
            invariant j<=p,i<a<=48,1<=p<=2,n==a*p,n<=96,nodes.all().len()==n,nodes.start()==start,
                forall|k:int|0<=k<i*p+j ==> #[trigger] chained(nodes.all(),start,k),
            decreases p-j
        {
            let address= *at(addrs,i);
            let port= *at(ports,j);
            let k=addrinfo_slot(i,p,j,a,n);
            let next=match next_slot(k,n) {Some(q)=>nodes.spot(q),None=>ptr::null_mut()};
            let node=Node {
                entry:Addrinfo {
                    flags:0,
                    family:address.family,
                    socktype:port.ty,
                    protocol:port.proto,
                    addrlen:family_size(address.family),
                    addr:sock_of(&nodes,k),
                    canon:name,
                    next,
                },
                sock:build_sock(address,port),
                block,
            };
            let ghost before=nodes.all();
            nodes.set(k,node);
            proof {
                assert forall|m:int|0<=m<i*p+(j+1) implies #[trigger] chained(nodes.all(),start,m) by {
                    if m<k {assert(chained(before,start,m));assert(nodes.all()[m]==before[m]);}
                }
            }
            j+=1;
        }
        assert((i+1)*p==i*p+p) by (nonlinear_arith);
        i+=1;
    }
    assert(forall|k:int|0<=k<n ==> #[trigger] chained(nodes.all(),start,k));
    nodes.spot(0)
}

global layout Node is size==88,align==8;

/// Where the `sockaddr` of node `k` will be.
#[inline(always)]
fn sock_of(nodes:&Room<'_,Node>,k:usize)->(r:*mut Sock)
    requires k<nodes.all().len(),
    ensures r@.addr==nodes.start()+k*caller::width::<Node>()+48,
{
    let node=nodes.spot(k);
    // The end of the node is an address too.
    let _=nodes.len();
    let _=nodes.spot(k+1);
    proof {
        assert((k+1)*caller::width::<Node>()==k*caller::width::<Node>()+caller::width::<Node>()) by (nonlinear_arith);
    }
    let at=node.addr()+48;
    node.with_addr(at) as *mut Sock
}

/// Appends the digits of a number at `len`.
fn append_num(b:&mut [u8],len:usize,value:u32)->(r:Option<usize>)
    ensures final(b).len()==old(b).len(),r.is_some() ==> len<r.unwrap()<=old(b).len(),
{
    let mut digits=[0u8;10];
    let mut from=10usize;
    let mut v=value;
    // Ten digits are enough for every value.
    while from>0
        invariant from<=10,
        ensures from<10,
        decreases from
    {
        from-=1;
        *at_mut(&mut digits,from)=b'0'+(v%10) as u8;
        v=v/10;
        if v==0 {break;}
    }
    let count=10-from;
    let size=b.len();
    if len>size || count>size-len {return None;}
    let mut i=0;
    while i<count
        invariant 0<count==10-from,i<=count,len+count<=size==b.len(),b.len()==old(b).len(),
        decreases count-i
    {
        *at_mut(b,len+i)= *at(&digits,from+i);
        i+=1;
    }
    Some(len+count)
}

/// Append `%` and the interface of a link-local address, or its number.
fn append_scope(buf:&mut [u8;256],len:usize,first:[u8;2],scope:u32,numeric:bool)->(r:Option<usize>)
    ensures r.is_some() ==> len<r.unwrap()<=256,
{
    if len>=256 {return None;}
    *at_mut(buf,len)=b'%';
    let link=first[0]==0xfe && first[1]&0xc0==0x80 || first[0]==0xff && first[1]&15==2;
    let mut name=[0u8;16];
    if !numeric && link && interface(scope,&mut name) {
        let text=terminated(&name);
        if text.len()>255-len {return None;}
        let mut i=0;
        while i<text.len()
            invariant i<=text.len(),text.len()<=255-len,len<256,
            decreases text.len()-i
        {
            *at_mut(buf,len+1+i)= *at(text,i);
            i+=1;
        }
        return Some(len+1+text.len());
    }
    append_num(buf,len+1,scope)
}

/// Hands out a text with its zero, if there is space for both.
#[inline(always)]
fn hand_out(mut to:Room<'_,u8>,text:&[u8],len:usize)->(r:bool)
    requires to.all().len()<=u32::MAX,len<=text.len(),
    ensures r==(len<to.all().len()),
{
    if !copyable(len,to.len() as u32) {return false;}
    let Some(s)=text.get(..len) else {return false;};
    to.copy(s);
    to.set(len,0);
    true
}

/// `getnameinfo` for the bytes of a `sockaddr` of a known family. An output of
/// no bytes is not asked for.
fn describe(sa:&[u8],family:i32,node:Room<'_,u8>,serv:Room<'_,u8>,flags:i32)->i32
    requires family==2 && sa.len()==16 || family==10 && sa.len()==28,
        node.all().len()<=u32::MAX,serv.all().len()<=u32::MAX,
{
    if node.len()!=0 {
        let mut buf=[0u8;256];
        let Some(ip)=sa.get(if family==INET {4} else {8}..) else {return FAMILY;};
        let scope=if family==INET6 {
            *at(sa,24) as u32+256*(*at(sa,25) as u32)+65536*(*at(sa,26) as u32)+16777216*(*at(sa,27) as u32)
        } else {0};
        let named=flags&1==0 && reverse_name(ip,family,scope,&mut buf);
        if !named {
            if flags&8!=0 {return NONAME;}
            write_address(ip,family,&mut buf);
        }
        let mut len=terminated(&buf).len();
        if !named && scope!=0 {
            let first=[*at(ip,0),*at(ip,1)];
            let Some(end)=append_scope(&mut buf,len,first,scope,flags&0x100!=0) else {return OVERFLOW;};
            len=end;
        }
        if !hand_out(node,&buf,len) {return OVERFLOW;}
    }
    if serv.len()!=0 {
        let p=256*(*at(sa,2) as u16)+*at(sa,3) as u16;
        let mut buf=[0u8;32];
        let named=if flags&2!=0 {0} else {service::by_port(p,if flags&16!=0 {17} else {6},&mut buf)};
        let len=if named!=0 {named} else {
            match append_num(&mut buf,0,p as u32) {Some(n)=>n,None=>0}
        };
        if !hand_out(serv,&buf,len) {return OVERFLOW;}
    }
    0
}

/// A UDP socket that is closed on exec.
#[verifier::external_body]
#[inline(always)]
fn datagrams(family:i32)->i32 {
    // SAFETY: no pointers.
    unsafe {socket(family,0x80002,17)}
}
/// Sets the state of cancellation, and gives the one from before.
#[verifier::external_body]
#[inline(always)]
fn cancelability(state:i32)->i32 {
    let mut old=0;
    // SAFETY: a live integer.
    unsafe {pthread_setcancelstate(state,&raw mut old);}
    old
}
#[verifier::external_body]
#[inline(always)]
fn connect_to(fd:i32,to:&Sock,len:u32)->i32
    requires len<=28,
{
    // SAFETY: `len` live bytes.
    unsafe {connect(fd,to.0.as_ptr().cast(),len)}
}
#[verifier::external_body]
#[inline(always)]
fn discard(fd:i32) {
    // SAFETY: no pointers; `reachable` opened the descriptor and closes it once.
    unsafe {close(fd);}
}

/// Zero if the kernel has a way to the loopback address of a family, otherwise
/// an errno.
fn reachable(family:i32)->i32
    requires family==2 || family==10,
{
    let mut s=[0u8;16];
    if family==INET {s[0]=127;s[3]=1;} else {s[15]=1;}
    let to=build_sock(Addr {family,scope:0,s,key:0},Port {ty:0,proto:0,n:65535});
    let fd=datagrams(family);
    if fd<0 {return errno();}
    let state=cancelability(1);
    let r=connect_to(fd,&to,family_size(family));
    let e=errno();
    cancelability(state);
    discard(fd);
    if r==0 {0} else {e}
}

/// Excludes a family without a usable loopback address. The flag is set if it was
/// the only one requested. An error is left in errno.
fn without(family:i32,candidate:i32)->(r:Result<(i32,bool),i32>)
    requires candidate==2 || candidate==10,
    ensures r matches Ok(k) ==> k.0==family && !k.1 || k.0==12-candidate && k.1==(family==candidate) && family!=12-candidate,
{
    if !probed(family,candidate) {return Ok((family,false));}
    let e=reachable(candidate);
    if e==0 {return Ok((family,false));}
    // EAFNOSUPPORT, EADDRNOTAVAIL, ENETDOWN, ENETUNREACH, EHOSTUNREACH
    if e==97 || e==99 || e==100 || e==101 || e==113 {return Ok(narrowed(family,candidate));}
    set_errno(e);
    Err(SYSTEM)
}

/// Restrict the family to those with a usable loopback address. The flag is
/// set if that excludes the only family requested.
fn address_config(family:i32)->Result<(i32,bool),i32> {
    let (family,first)=match without(family,INET) {Ok(r)=>r,Err(e)=>{return Err(e);}};
    let (family,second)=match without(family,INET6) {Ok(r)=>r,Err(e)=>{return Err(e);}};
    Ok((family,first||second))
}

/// # Safety
/// As for `getnameinfo`.
#[inline(always)]
unsafe fn name_info(sa:*const u8,sl:u32,node:*mut u8,nodelen:u32,serv:*mut u8,servlen:u32,flags:i32)->i32
    requires sl>0 ==> lendable(sa as *mut u8,sl as int),
        node@.addr!=0 ==> lendable(node,nodelen as int),
        serv@.addr!=0 ==> lendable(serv,servlen as int),
{
    proof {caller::layouts();}
    if sl<2 {return FAMILY;}
    // SAFETY: caller contract: `sl` bytes.
    let head=unsafe {bytes(sa,2)};
    let family= *at(head,0) as i32+256*(*at(head,1) as i32);
    let len=family_size(family);
    if len==0 || sl<len {return FAMILY;}
    // SAFETY: caller contract; the length was compared. A null output has no bytes.
    let (sa,node,serv)=unsafe {(
        bytes(sa,len as usize),
        Room::new(node,if node.addr()==0 {0} else {nodelen as usize}),
        Room::new(serv,if serv.addr()==0 {0} else {servlen as usize}),
    )};
    describe(sa,family,node,serv,flags)
}
}
fn ports(
    service: Option<&Text<'_, u8>>,
    ty: i32,
    mut proto: i32,
    flags: i32,
) -> Result<([Port; 2], usize), i32> {
    match ty {
        1 => {
            if proto != 0 && proto != 6 {
                return Err(SERVICE);
            }
            proto = 6;
        }
        2 => {
            if proto != 0 && proto != 17 {
                return Err(SERVICE);
            }
            proto = 17;
        }
        0 => {}
        _ => {
            if service.is_some() {
                return Err(SERVICE);
            }
            // The reference keeps both in a byte.
            let (ty, proto) = (ty & 255, proto & 255);
            return Ok(([Port { ty, proto, n: 0 }; 2], 1));
        }
    }
    let n = if let Some(service) = service {
        if *service.peek() == 0 {
            return Err(SERVICE);
        }
        let (port, whole) = service::number(service);
        if !whole {
            if flags & NUMERICSERV != 0 {
                return Err(NONAME);
            }
            let mut out = [Port::NONE; 2];
            // As for a number, another protocol does not restrict the search.
            let want = if matches!(proto, 6 | 17) { proto } else { 0 };
            return match service::by_name(service.slice(), want, &mut out) {
                Ok(0) | Err(2 | 13 | 20) => Err(SERVICE),
                Ok(n) => Ok((out, n)),
                Err(_) => Err(SYSTEM),
            };
        }
        u16::try_from(port).map_err(|_| SERVICE)?
    } else {
        0
    };
    let tcp = Port { ty: 1, proto: 6, n };
    let udp = Port {
        ty: 2,
        proto: 17,
        n,
    };
    // Any protocol but UDP includes TCP, and any but TCP includes UDP.
    Ok(if proto == 17 {
        ([udp, udp], 1)
    } else if proto == 6 {
        ([tcp, tcp], 1)
    } else {
        ([tcp, udp], 2)
    })
}
/// # Safety
/// C pointers must satisfy the addrinfo API: optional valid strings/hints;
/// out points to writable storage and does not alias inputs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getaddrinfo(
    host: *const c_char,
    service: *const c_char,
    hint: *const Addrinfo,
    out: *mut *mut Addrinfo,
) -> i32 {
    if host.is_null() && service.is_null() {
        return NONAME;
    }
    // SAFETY: caller contract.
    let (flags, af, ty, proto) = unsafe { hint.as_ref() }.map_or((0, 0, 0, 0), |h| {
        (h.flags, h.family, h.socktype, h.protocol)
    });
    if flags & !(0x3f | NUMERICSERV) != 0 {
        return BADFLAGS;
    }
    if !matches!(af, 0 | INET | INET6) {
        return FAMILY;
    }
    let (af, excluded) = if flags & ADDRCONFIG != 0 {
        match address_config(af) {
            Ok(r) => r,
            Err(e) => return e,
        }
    } else {
        (af, false)
    };
    // SAFETY: caller contract.
    let text = |p: *const c_char| (!p.is_null()).then(|| unsafe { Text::bytes(p.cast()) });
    let (ports, pcount) = match ports(text(service).as_ref(), ty, proto, flags) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let mut addrs = [Addr::EMPTY; 48];
    let mut canon = [0u8; 256];
    let (acount, canon) = match names(text(host).as_ref(), af, flags, &mut addrs, &mut canon) {
        Ok(r) => r,
        Err(e) => return e,
    };
    if excluded {
        return NODATA;
    }
    let Some(fresh) = allocate(count(acount, pcount)) else {
        return MEMORY;
    };
    let first = fill(fresh, canon, &addrs, acount, &ports, pcount);
    // SAFETY: caller contract.
    unsafe { out.write(first.cast()) };
    0
}
/// # Safety
/// Nonnull input is a valid exclusively owned, noncyclic, disjoint chain
/// produced by this resolver, or a detached segment of one such chain.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freeaddrinfo(mut entry: *mut Addrinfo) {
    if entry.is_null() {
        return;
    }
    let block = unsafe { (*entry.cast::<Node>()).block }.cast::<Block>();
    let mut n = 0;
    while !entry.is_null() {
        n += 1;
        entry = unsafe { (*entry).next }.cast();
    }
    let release = unsafe {
        (*block)
            .left
            .try_update(Ordering::AcqRel, Ordering::Acquire, |live| {
                release_count(live, n)
            })
    };
    if release.ok() == Some(n) {
        unsafe { free(block.cast()) }
    }
}
/// # Safety
/// Valid aligned sockaddr of the supplied family and writable nonoverlapping
/// optional output buffers of the given lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getnameinfo(
    sa: *const u8,
    sl: u32,
    node: *mut c_char,
    nodelen: u32,
    serv: *mut c_char,
    servlen: u32,
    flags: i32,
) -> i32 {
    // SAFETY: the same contract.
    unsafe { name_info(sa, sl, node.cast(), nodelen, serv.cast(), servlen, flags) }
}
#[unsafe(no_mangle)]
pub extern "C" fn gai_strerror(error: i32) -> *const c_char {
    message(match error {
        -1 => c"Invalid flags",
        -2 => c"Name does not resolve",
        -3 => c"Try again",
        -4 => c"Non-recoverable error",
        -5 => c"Name has no usable address",
        -6 => c"Unrecognized address family or invalid length",
        -7 => c"Unrecognized socket type",
        -8 => c"Unrecognized service",
        -10 => c"Out of memory",
        -11 => c"System error",
        -12 => c"Overflow",
        _ => c"Unknown error",
    })
}
fn message(text: &'static CStr) -> *const c_char {
    // SAFETY: null selects the calling thread's locale.
    unsafe { translate::translated(text, translate::LC_MESSAGES, ptr::null()) }
}

verus! {
fn host_error_code(code:i32)->(r:u8)
 ensures r<=4, r==if 1<=code<=4{code as int}else{0int}
{ match code { 1..=4 => code as u8, _ => 0 } }
}
#[unsafe(no_mangle)]
extern "C" fn hstrerror(code: i32) -> *const c_char {
    message(match host_error_code(code) {
        1 => c"Host not found",
        2 => c"Try again",
        3 => c"Non-recoverable error",
        4 => c"Address not available",
        _ => c"Unknown error",
    })
}
