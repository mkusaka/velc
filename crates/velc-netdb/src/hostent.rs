//! Packing of resolver results into `struct hostent` and the caller's buffer.
use super::{
    Addr, INET, INET6, NONAME,
    caller::{Room, Text, at, bytes, extent},
    errno, names, reverse_name, write_address,
};
use core::{ffi::c_char, mem::MaybeUninit, ptr};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;

/// `struct hostent` of a C caller, which need not have values.
#[repr(C)]
struct Hostent {
    name: MaybeUninit<*mut u8>,
    aliases: MaybeUninit<*mut *mut u8>,
    family: MaybeUninit<i32>,
    width: MaybeUninit<i32>,
    addresses: MaybeUninit<*mut *mut u8>,
}
const _: () = assert!(
    INET == 2
        && INET6 == 10
        && size_of::<Hostent>() == 32
        && align_of::<Hostent>() == 8
        && core::mem::offset_of!(Hostent, family) == 16
        && core::mem::offset_of!(Hostent, width) == 20
        && core::mem::offset_of!(Hostent, addresses) == 24
);

verus! {
struct Layout {
    aliases: usize,
    list: usize,
    data: usize,
    canon: usize,
    alias: Option<usize>,
}

// Every family but AF_INET6 is looked up as given and reported four bytes wide.
#[inline(always)]
fn forward_width(family: i32) -> (r: usize)
    ensures r == if family == 10i32 { 16usize } else { 4usize },
{
    if family == 10i32 { 16 } else { 4 }
}

spec fn rounded_padding(addr: usize)->int { (8-(addr as int%8))%8 }

#[inline(always)]
fn layout(addr:usize,cap:usize,n:usize,w:usize,name:usize,canon:usize,copy_alias:bool)
    ->(r:Option<Layout>)
    requires 1<=n<=48, (w==4||w==16), name<isize::MAX, canon<=255,
    ensures
        r.is_some() == (cap as int>=rounded_padding(addr)+32+(n as int+1)*(8+w as int)+name+canon+2),
        match r {
            Some(p) =>
                p.aliases as int==rounded_padding(addr) && p.aliases<8 &&
                (addr as int+p.aliases as int)%8==0 &&
                p.list as int==p.aliases as int+24 &&
                p.data as int==p.list as int + 8*(n as int+1) &&
                p.canon as int==p.data as int+n as int*w as int &&
                p.alias.is_some()==copy_alias &&
                (copy_alias==> p.alias.unwrap() as int==p.canon as int+canon as int+1) &&
                p.canon as int+canon as int+1+(if copy_alias {name as int+1}else{0int})<=cap,
            None => true,
        }
{
    let rem=addr%8;
    let pad=if rem==0 {0}else{8-rem};
    let list=pad+24;
    let data=list+8*(n+1);
    let nbytes=n*w;
    let cname=data+nbytes;
    let after=cname+canon+1;
    // Keep the pinned reference's conservative 8+width surplus, and
    // reserve a second spelling even when alias[1] will be NULL.
    let need=after+name+1+8+w;
    proof{
        use vstd::arithmetic::div_mod::{lemma_fundamental_div_mod,lemma_fundamental_div_mod_converse};
        lemma_fundamental_div_mod(addr as int,8);
        lemma_fundamental_div_mod_converse(addr as int+pad as int,8,
          addr as int/8+if rem==0{0int}else{1int},0);
        assert((n as int+1)*(8+w as int)==8*(n as int+1)+n as int*w as int+w as int) by(nonlinear_arith);
    }
    if cap<need {None} else {
        Some(Layout {
            aliases:pad,list,data,canon:cname,
            alias:if copy_alias{Some(after)}else{None},
        })
    }
}

#[inline(always)]
fn translate(e:i32,errno:i32)->(out:(i32,i32))
    ensures
        e==-2 ==> out==(0,1),
        e==-5 ==> out==(0,4),
        e==-3 ==> out==(11,2),
        e==-11 ==> out==(errno,3),
        !(e==-2||e==-5||e==-3||e==-11) ==> out==(74,3)
{
    match e {
        -2=>(0,1),
        -5=>(0,4),
        -3=>(11,2),
        -11=>(errno,3),
        _=>(74,3),
    }
}
}

verus! {
/// The `size` bytes at `p` lie in the `cap` bytes from `start` on.
spec fn within<T>(p:*mut T,size:int,start:int,cap:int)->bool {
    start<=p@.addr && p@.addr+size<=start+cap
}
/// The first `n` elements hold the addresses `first`, `first+width`, and so on.
spec fn spread(list:Seq<MemContents<*mut u8>>,n:int,first:int,width:int)->bool {
    forall|i:int|0<=i<n ==> (#[trigger] list[i]).is_init() && list[i].value()@.addr==first+i*width
}

/// Where the results are that `struct hostent` points to.
struct Entry {name:*mut u8,aliases:*mut *mut u8,addresses:*mut *mut u8}

fn same(a:&[u8],b:&[u8])->(r:bool)
    ensures r==(a@==b@),
{
    if a.len()!=b.len() {return false;}
    let mut i=0;
    while i<a.len()
        invariant a.len()==b.len(),i<=a.len(),forall|j:int|0<=j<i ==> a@[j]==b@[j],
        decreases a.len()-i
    {
        if *at(a,i)!=*at(b,i) {return false;}
        i+=1;
    }
    assert(a@=~=b@);
    true
}

/// A string with its zero.
#[inline(always)]
fn put_string(mut to:Room<'_,u8>,s:&[u8])->(r:*mut u8)
    requires to.all().len()>s.len(),
    ensures r@.addr==to.start(),
{
    let n=s.len();
    to.copy(s);
    to.set(n,0);
    to.spot(0)
}

/// The addresses, one behind the other, and pointers to them with a null pointer
/// at the end.
#[inline(always)]
fn put_addresses(list:&mut Room<'_,*mut u8>,area:Room<'_,u8>,addrs:&[Addr;48],n:usize,width:usize)
    requires 1<=n<=48,width==4||width==16,
        old(list).all().len()==n+1,area.all().len()==n*width,
    ensures final(list).start()==old(list).start(),final(list).all().len()==n+1,
        spread(final(list).all(),n as int,area.start(),width as int),
        final(list).all()[n as int].is_init(),final(list).all()[n as int].value()@.addr==0,
{
    let mut left=area;
    let mut i=0;
    while i<n
        invariant i<=n<=48,width==4||width==16,list.all().len()==n+1,list.start()==old(list).start(),
            left.all().len()==(n-i)*width,left.start()==area.start()+i*width,
            spread(list.all(),i as int,area.start(),width as int),
        decreases n-i
    {
        broadcast use vstd::layout::layout_of_primitives;
        assert(super::caller::width::<u8>()==1);
        assert((n-i)*width>=width && (n-i)*width-width==(n-(i+1))*width && (i+1)*width==i*width+width) by (nonlinear_arith)
            requires i<n;
        let (mut one,rest)=left.split(width);
        let a=at(addrs,i);
        if let Some(s)=a.s.get(..width) {one.copy(s);}
        let ghost before=list.all();
        list.set(i,one.spot(0));
        proof {
            assert forall|j:int|0<=j<i+1 implies (#[trigger] list.all()[j]).is_init()
                && list.all()[j].value()@.addr==area.start()+j*width by {
                if j<i {assert(list.all()[j]==before[j]);}
            }
        }
        left=rest;
        i+=1;
    }
    let ghost before=list.all();
    list.set(n,ptr::null_mut());
    proof {
        assert forall|j:int|0<=j<n implies (#[trigger] list.all()[j]).is_init()
            && list.all()[j].value()@.addr==area.start()+j*width by {
            assert(list.all()[j]==before[j]);
        }
    }
}

/// Lays out the names and addresses in the buffer of the C caller. None if it is
/// too small, by the rule of musl, which asks for a little more than it uses.
fn pack(buf:Room<'_,u8>,addrs:&[Addr;48],n:usize,width:usize,canonical:&[u8],text:&[u8])->(r:Option<Entry>)
    requires 1<=n<=48,width==4||width==16,canonical.len()<=255,text.len()<isize::MAX,
    ensures
        r.is_some()==(buf.all().len()>=rounded_padding(buf.start() as usize)+32+(n+1)*(8+width)+text.len()+canonical.len()+2),
        r.is_some() ==> {
            let (e,start,cap)=(r.unwrap(),buf.start(),buf.all().len() as int);
            &&& e.aliases@.addr as int%8==0 && within(e.aliases,24,start,cap)
            &&& e.addresses@.addr as int%8==0 && within(e.addresses,8*(n+1),start,cap)
            &&& within(e.name,canonical.len()+1,start,cap)
        },
{
    broadcast use vstd::layout::layout_of_primitives;
    assert(super::caller::width::<u8>()==1);
    let copy_alias=!same(text,canonical);
    let start=buf.addr();
    let Some(p)=layout(start,buf.len(),n,width,text.len(),canonical.len(),copy_alias) else {return None;};
    let ghost total=buf.all().len();
    assert(n*width<=48*16) by (nonlinear_arith) requires 1<=n<=48,width==4||width==16;
    let (_,rest)=buf.split(p.aliases);
    let (aliases,rest)=rest.split(p.list-p.aliases);
    let (list,rest)=rest.split(p.data-p.list);
    let (area,rest)=rest.split(p.canon-p.data);
    let (name,rest)=rest.split(canonical.len()+1);
    let mut aliases=aliases.pointers();
    let mut list=list.pointers();
    put_addresses(&mut list,area,addrs,n,width);
    assert(list.start()==start+p.list && area.start()==start+p.data);
    let first=put_string(name,canonical);
    let second=if p.alias.is_some() {put_string(rest,text)} else {ptr::null_mut()};
    aliases.set(0,first);
    aliases.set(1,second);
    aliases.set(2,ptr::null_mut());
    Some(Entry{name:first,aliases:aliases.spot(0),addresses:list.spot(0)})
}
}

/// C caller must supply a live NUL-terminated name and valid disjoint outputs.
#[unsafe(no_mangle)]
unsafe extern "C" fn gethostbyname_r(
    name: *const c_char,
    h: *mut Hostent,
    buf: *mut u8,
    cap: usize,
    result: *mut *mut Hostent,
    error: *mut i32,
) -> i32 {
    // SAFETY: the same contract.
    unsafe { gethostbyname2_r(name, INET, h, buf, cap, result, error) }
}

/// As above.
#[unsafe(no_mangle)]
unsafe extern "C" fn gethostbyname2_r(
    name: *const c_char,
    family: i32,
    h: *mut Hostent,
    buf: *mut u8,
    cap: usize,
    result: *mut *mut Hostent,
    error: *mut i32,
) -> i32 {
    // SAFETY: caller contract.
    unsafe { result.write(ptr::null_mut()) };
    let width = forward_width(family);
    let mut addrs = [Addr::EMPTY; 48];
    let mut canon = [0u8; 256];
    // SAFETY: caller contract.
    let name = (!name.is_null()).then(|| unsafe { Text::bytes(name.cast()) });
    // AI_CANONNAME does not affect the lookup.
    let found = match name {
        None => Err(NONAME),
        Some(ref text) => {
            names(name.as_ref(), family, 2, &mut addrs, &mut canon).map(|v| (v, text.slice()))
        }
    };
    let ((n, canonical), text) = match found {
        Ok(v) => v,
        Err(e) => {
            let (ret, host_errno) = translate(e, errno());
            // SAFETY: caller contract.
            unsafe { error.write(host_errno) };
            return ret;
        }
    };
    // SAFETY: caller contract; the members need not have values.
    let out = unsafe { &mut *h };
    // Pinned ERANGE behavior: publish only the two integer fields.
    out.family.write(family);
    out.width.write(width as i32);
    // SAFETY: caller contract.
    let buf = unsafe { Room::new(buf, extent(cap)) };
    let Some(entry) = pack(buf, &addrs, n, width, canonical, text) else {
        return 34;
    };
    out.name.write(entry.name);
    out.aliases.write(entry.aliases);
    out.addresses.write(entry.addresses);
    // SAFETY: caller contract.
    unsafe { result.write(h) };
    0
}

verus! {
#[inline(always)]
fn reverse_width(family: i32, len: u32) -> (w: usize)
    ensures w == if family == 2 && len == 4 {4usize}
        else if family == 10 && len == 16 {16usize} else {0usize},
{
    // Linux AF_INET / AF_INET6; keep the ABI values in this verified helper.
    if family == 2 && len == 4 { 4 }
    else if family == 10 && len == 16 { 16 }
    else { 0 }
}

#[inline(always)]
fn reverse_layout(addr: usize, cap: usize, width: usize)
    -> (r: Option<(usize, usize, usize, usize)>)
    requires width == 4 || width == 16,
    ensures
        r.is_some() == (cap as int > rounded_padding(addr) + 32 + width as int),
        r.is_some() ==> r.unwrap().0 as int == rounded_padding(addr)
            && r.unwrap().0 < 8 && (addr as int + r.unwrap().0 as int) % 8 == 0
            && r.unwrap().1 as int == r.unwrap().0 as int + 16
            && r.unwrap().2 as int == r.unwrap().1 as int + 16
            && r.unwrap().3 as int == r.unwrap().2 as int + width as int
            && r.unwrap().3 < cap,
{
    let rem = addr % 8;
    let addr_list = if rem == 0 { 0 } else { 8 - rem };
    let aliases = addr_list + 16;
    let data = aliases + 16;
    let name = data + width;
    if cap <= name { None } else { Some((addr_list, aliases, data, name)) }
}

#[inline(always)]
fn numeric_name_end(bytes: &[u8]) -> (r: Option<usize>)
    ensures
        r.is_some() ==> 0 < r.unwrap() < bytes.len()
            && bytes[r.unwrap() as int] == 0
            && (forall|i:int| 0 <= i < r.unwrap() ==> #[trigger] bytes[i] != 0),
        r.is_none() ==> bytes.len() == 0 || bytes[0] == 0
            || (forall|i:int| 0 <= i < bytes.len() ==> #[trigger] bytes[i] != 0),
{
    if bytes.is_empty() || bytes[0] == 0 {
        return None;
    }
    let mut at = 1;
    while at < bytes.len()
        invariant 1 <= at <= bytes.len(),
            forall|i:int| 0 <= i < at ==> #[trigger] bytes[i] != 0,
        decreases bytes.len() - at,
    {
        if bytes[at] == 0 {
            return Some(at);
        }
        at += 1;
    }
    None
}

#[inline(always)]
fn reverse_name_fits(name: usize, cap: usize, bytes: usize) -> (r: bool)
    requires name < cap,
    ensures r == ((name as int) + (bytes as int) < (cap as int)),
{
    bytes < cap - name
}

/// The part of the answer that does not depend on the name, and the space for the
/// name. None if there is no byte for it.
#[inline(always)]
fn reverse_pack<'a>(buf:Room<'a,u8>,target:&[u8;16],width:usize)->(r:Option<(Entry,Room<'a,u8>)>)
    requires width==4||width==16,
    ensures
        r.is_some()==(buf.all().len()>rounded_padding(buf.start() as usize)+32+width),
        r.is_some() ==> {
            let (e,start,cap,name)=(r.unwrap().0,buf.start(),buf.all().len() as int,r.unwrap().1);
            &&& e.aliases@.addr as int%8==0 && within(e.aliases,16,start,cap)
            &&& e.addresses@.addr as int%8==0 && within(e.addresses,16,start,cap)
            &&& e.name@.addr==name.start() && within(e.name,name.all().len() as int,start,cap)
            &&& name.all().len()==cap-(rounded_padding(start as usize)+32+width) && name.all().len()>0
        },
{
    broadcast use vstd::layout::layout_of_primitives;
    assert(super::caller::width::<u8>()==1);
    let Some((from,_,_,_))=reverse_layout(buf.addr(),buf.len(),width) else {return None;};
    let (_,rest)=buf.split(from);
    let (list,rest)=rest.split(16);
    let (aliases,rest)=rest.split(16);
    let (mut address,name)=rest.split(width);
    let mut list=list.pointers();
    let mut aliases=aliases.pointers();
    if let Some(s)=target.get(..width) {address.copy(s);}
    list.set(0,address.spot(0));
    list.set(1,ptr::null_mut());
    aliases.set(0,name.spot(0));
    aliases.set(1,ptr::null_mut());
    Some((Entry{name:name.spot(0),aliases:aliases.spot(0),addresses:list.spot(0)},name))
}

/// The name with its zero, if there is space for both.
#[inline(always)]
fn reverse_store(name:Room<'_,u8>,canonical:&[u8;256],bytes:usize)->(r:bool)
    requires bytes<256,name.all().len()>0,
    ensures r==(bytes<name.all().len()),
{
    if !reverse_name_fits(0,name.len(),bytes) {return false;}
    let Some(s)=canonical.get(..bytes) else {return false;};
    put_string(name,s);
    true
}
}

// # Safety
// Valid non-overlapping caller objects for the two output integers/pointers,
// Hostent record and supplied byte extent. The address is readable for the
// admitted AF_INET/AF_INET6 width. Raw C pointer validity and pointer writes
// are not proved by the value-layout helpers.
#[unsafe(no_mangle)]
unsafe extern "C" fn gethostbyaddr_r(
    ip: *const u8,
    len: u32,
    family: i32,
    h: *mut Hostent,
    buf: *mut u8,
    cap: usize,
    res: *mut *mut Hostent,
    err: *mut i32,
) -> i32 {
    const NO_RECOVERY: i32 = 3;
    const EINVAL: i32 = 22;
    const ERANGE: i32 = 34;
    const EBADMSG: i32 = 74;

    // SAFETY: caller contract.
    unsafe { res.write(ptr::null_mut()) };
    let width = reverse_width(family, len);
    if width == 0 {
        // SAFETY: caller contract.
        unsafe { err.write(NO_RECOVERY) };
        return EINVAL;
    }
    // The pin snapshots valid-width IP bytes before the strict buffer gate.
    // Reuse that snapshot for the later address payload (input is immutable
    // for the call); neither the caller buffer nor hostent is written yet.
    let mut target = Addr::EMPTY;
    // SAFETY: caller contract.
    Room::over(&mut target.s).copy(unsafe { bytes(ip, width) });
    // SAFETY: caller contract.
    let buf = unsafe { Room::new(buf, extent(cap)) };
    let Some((entry, name)) = reverse_pack(buf, &target.s, width) else {
        return ERANGE;
    };
    // SAFETY: caller contract; the members need not have values.
    let out = unsafe { &mut *h };
    out.addresses.write(entry.addresses);
    out.aliases.write(entry.aliases);
    let mut canonical = [0u8; 256];
    if !reverse_name(&target.s, family, 0, &mut canonical) {
        write_address(&target.s, family, &mut canonical);
    }
    let Some(length) = numeric_name_end(&canonical) else {
        // SAFETY: caller contract.
        unsafe { err.write(NO_RECOVERY) };
        return EBADMSG;
    };
    if !reverse_store(name, &canonical, length) {
        return ERANGE;
    }
    out.family.write(family);
    out.width.write(width as i32);
    out.name.write(entry.name);
    // SAFETY: caller contract.
    unsafe { res.write(h) };
    0
}
