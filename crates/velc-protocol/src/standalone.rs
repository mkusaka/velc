#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::ffi::{CStr, c_char};
use core::ptr;
use vstd::prelude::*;

// This is the fixed protocol-name inventory specified by the musl 1.2.6
// compatibility profile; not a resolver or a view of /etc/protocols.
const TABLE: [(i32, &[u8]); 36] = [
    (0, b"ip\0"),
    (1, b"icmp\0"),
    (2, b"igmp\0"),
    (3, b"ggp\0"),
    (4, b"ipencap\0"),
    (5, b"st\0"),
    (6, b"tcp\0"),
    (8, b"egp\0"),
    (12, b"pup\0"),
    (17, b"udp\0"),
    (20, b"hmp\0"),
    (22, b"xns-idp\0"),
    (27, b"rdp\0"),
    (29, b"iso-tp4\0"),
    (36, b"xtp\0"),
    (37, b"ddp\0"),
    (38, b"idpr-cmtp\0"),
    (41, b"ipv6\0"),
    (43, b"ipv6-route\0"),
    (44, b"ipv6-frag\0"),
    (45, b"idrp\0"),
    (46, b"rsvp\0"),
    (47, b"gre\0"),
    (50, b"esp\0"),
    (51, b"ah\0"),
    (57, b"skip\0"),
    (58, b"ipv6-icmp\0"),
    (59, b"ipv6-nonxt\0"),
    (60, b"ipv6-opts\0"),
    (73, b"rspf\0"),
    (81, b"vmtp\0"),
    (89, b"ospf\0"),
    (94, b"ipip\0"),
    (98, b"encap\0"),
    (103, b"pim\0"),
    (255, b"raw\0"),
];
const _: () = {
    let mut i = 0;
    while i < TABLE.len() {
        let (id, name) = TABLE[i];
        assert!(0 <= id && id <= 255 && (i == 0 || TABLE[i - 1].0 < id));
        assert!(name.len() > 1 && name[name.len() - 1] == 0);
        let mut j = 0;
        while j + 1 < name.len() {
            assert!(name[j] != 0);
            j += 1;
        }
        i += 1;
    }
};

#[repr(C)]
pub struct ProtoEnt {
    p_name: *mut c_char,
    p_aliases: *mut *mut c_char,
    p_proto: i32,
}
const _: () = assert!(
    core::mem::size_of::<ProtoEnt>() == 24
        && core::mem::offset_of!(ProtoEnt, p_aliases) == 8
        && core::mem::offset_of!(ProtoEnt, p_proto) == 16
);
static mut CURSOR: usize = 0;
static mut ALIASES: *mut c_char = ptr::null_mut();
static mut RESULT: ProtoEnt = ProtoEnt {
    p_name: ptr::null_mut(),
    p_aliases: ptr::null_mut(),
    p_proto: 0,
};

verus! {
fn take(at: usize,n: usize)->(r:Option<(usize,usize)>)
    ensures r.is_some() <==> at<n,
        r.is_some() ==> r.unwrap().0==at && r.unwrap().1==at+1 && r.unwrap().1<=n
{ if at<n {Some((at,at+1))} else {None} }

fn same(a:&[u8], b:&[u8])->(r:bool)
    ensures r <==> a@==b@
{
    if a.len()!=b.len(){return false}
    let mut i=0usize;
    while i<a.len()
      invariant i<=a.len(),a.len()==b.len(),
          forall|k:int| 0<=k<i ==> #[trigger] a@[k]==b@[k]
      decreases a.len()-i
    {
        if a[i]!=b[i] {return false}
        i+=1;
    }
    assert(a@ =~= b@);
    true
}
fn find_id(table:&[(i32,&[u8])],key:i32)->(r:Option<usize>)
    ensures
        r.is_some() ==> r.unwrap()<table@.len() && table@[r.unwrap() as int].0==key,
        forall|k:int| 0<=k<(if r.is_some(){r.unwrap() as int}else{table@.len() as int})
            ==> (#[trigger] table@[k]).0!=key
{
    let mut i=0usize;
    while i<table.len()
        invariant i<=table.len(), forall|k:int| 0<=k<i ==> (#[trigger] table@[k]).0!=key
        decreases table.len()-i
    {
        if table[i].0==key {return Some(i)}
        i+=1;
    }
    None
}
fn find_name(table:&[(i32,&[u8])],key:&[u8])->(r:Option<usize>)
    ensures
        r.is_some() ==> r.unwrap()<table@.len() && table@[r.unwrap() as int].1@==key@,
        forall|k:int| 0<=k<(if r.is_some(){r.unwrap() as int}else{table@.len() as int})
            ==> (#[trigger] table@[k]).1@!=key@
{
    let mut i=0usize;
    while i<table.len()
        invariant i<=table.len(), forall|k:int| 0<=k<i ==> (#[trigger] table@[k]).1@!=key@
        decreases table.len()-i
    {
        if same(table[i].1,key) {return Some(i)}
        i+=1;
    }
    None
}
fn plan(start: Option<usize>, n:usize) -> (p:(usize,Option<usize>,bool))
    requires start.is_some() ==> start.unwrap()<n
    ensures
        if start.is_some() {
            p.0==start.unwrap()+1 && p.1==start && p.2
        }else if n!=0{
            p.0==n && p.1==Some((n-1) as usize) && !p.2
        }else{p==(0usize,None,false)},
        p.0<=n && (p.1.is_some() ==> p.1.unwrap()<n)
{
    match start {
        Some(index)=>(index+1,Some(index),true),
        None if n!=0=>(n,Some(n-1),false),
        None=>(0,None,false),
    }
}

}
/// # Safety
/// The non-reentrant protocol APIs and borrowed result objects must be
/// externally serialized. Optional stayopen is ignored by this profile.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setprotoent(_stayopen: i32) {
    unsafe { (&raw mut CURSOR).write(0) };
}
/// # Safety
/// The non-reentrant protocol APIs and borrowed results require serialization.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn endprotoent() {
    unsafe { (&raw mut CURSOR).write(0) };
}
/// # Safety
/// Calls and subsequent use of the borrowed record must be serialized.
/// The string in the record is read-only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getprotoent() -> *mut ProtoEnt {
    let cur = unsafe { (&raw const CURSOR).read() };
    let Some((idx, next)) = take(cur, TABLE.len()) else {
        return ptr::null_mut();
    };
    unsafe { (&raw mut CURSOR).write(next) };
    unsafe { publish(idx) }
}

unsafe fn publish(idx: usize) -> *mut ProtoEnt {
    let Some(&(id, bytes)) = TABLE.get(idx) else {
        return ptr::null_mut();
    };
    let out = &raw mut RESULT;
    unsafe {
        out.write(ProtoEnt {
            p_name: bytes.as_ptr().cast_mut().cast(),
            p_aliases: &raw mut ALIASES,
            p_proto: id,
        })
    };
    out
}

// Under the non-reentrant API's serialization contract only the last
// published record can be seen. A miss still publishes the last row and
// exhausts the global enumeration cursor, matching the reference.
unsafe fn finish(found: Option<usize>) -> *mut ProtoEnt {
    let (next, idx, matched) = plan(found, TABLE.len());
    unsafe { (&raw mut CURSOR).write(next) };
    let out = match idx {
        Some(i) => unsafe { publish(i) },
        None => ptr::null_mut(),
    };
    if matched { out } else { ptr::null_mut() }
}
/// # Safety
/// Name is a readable NUL-terminated string; borrowed protocol API storage
/// is externally serialized as in getprotoent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getprotobyname(name: *const c_char) -> *mut ProtoEnt {
    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes_with_nul();
    unsafe { finish(find_name(&TABLE, bytes)) }
}
/// # Safety
/// Borrowed protocol API storage is externally serialized as in getprotoent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getprotobynumber(id: i32) -> *mut ProtoEnt {
    unsafe { finish(find_id(&TABLE, id)) }
}
