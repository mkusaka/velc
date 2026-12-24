//! Runtime loads are serialized by the owning thread. Metadata belongs
//! to the process until exit. A handle points to the matching link_map
//! prefix; even after dlclose it must not be recycled under musl rules.
use super::super::{binding, bootstrap, layout, mapping, relocs, tables};
use super::{ACTIVE, Map, kernel, lib};
use core::{
    ffi::{CStr, c_char},
    mem::MaybeUninit,
    ptr,
};
use vstd::prelude::*;

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Loaded {
    pub(crate) map: Map,
    pub(crate) module: usize,
    pub(crate) image: tables::Module,
    device: u64,
    inode: u64,
    global: bool,
    sequence: usize,
    extent: usize,
    children: [u8; 8],
}
const MAX: usize = 32;
pub(super) const CHAIN: usize = 8;
pub(crate) const NO_DEPENDENCY: usize = usize::MAX;
static mut IMAGES: [MaybeUninit<Loaded>; MAX] = [MaybeUninit::uninit(); MAX];
static mut COUNT: usize = 0;
static mut FINISHED: usize = 0;
static mut EXITING: bool = false;

#[cfg(target_arch = "x86_64")]
const NOFOLLOW: i32 = 0x20000;
#[cfg(target_arch = "aarch64")]
const NOFOLLOW: i32 = 0x8000;

#[cfg(target_arch = "x86_64")]
#[repr(C)]
struct NativeStat {
    dev: u64,
    ino: u64,
    links: u64,
    mode: u32,
    uid: u32,
    gid: u32,
    unused: u32,
    rdev: u64,
    size: i64,
    remaining: [i64; 11],
}
#[cfg(target_arch = "aarch64")]
#[repr(C)]
struct NativeStat {
    dev: u64,
    ino: u64,
    mode: u32,
    links: u32,
    uid: u32,
    gid: u32,
    rdev: u64,
    unused: u64,
    size: i64,
    remaining: [i64; 9],
}
const _: () = {
    assert!(core::mem::size_of::<Map>() == 40);
    assert!(core::mem::offset_of!(Loaded, map) == 0);
    assert!(core::mem::size_of::<NativeStat>() == STAT_BYTES);
    assert!(core::mem::offset_of!(NativeStat, size) == 48);
    assert!(core::mem::offset_of!(NativeStat, mode) == STAT_MODE);
};
#[cfg(target_arch = "x86_64")]
const STAT_BYTES: usize = 144;
#[cfg(target_arch = "aarch64")]
const STAT_BYTES: usize = 128;
#[cfg(target_arch = "x86_64")]
const STAT_MODE: usize = 24;
#[cfg(target_arch = "aarch64")]
const STAT_MODE: usize = 16;
unsafe extern "C" {
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn fstat(fd: i32, info: *mut NativeStat) -> i32;
    fn mmap(start: usize, length: usize, prot: i32, flags: i32, fd: i32, offset: i64) -> usize;
    fn munmap(start: usize, n: usize) -> i32;
    fn malloc(bytes: usize) -> *mut core::ffi::c_void;
    fn _Exit(status: i32) -> !;
    fn free(p: *mut core::ffi::c_void);
    fn __velc_tls_next() -> usize;
    fn __velc_tls_install(
        id: usize,
        source: usize,
        files: usize,
        memory: usize,
        align: usize,
    ) -> bool;
    fn __tls_get_addr(request: *const usize) -> usize;
}

verus! {
fn acceptable(mode:u32,length:i64)->(r:bool)
    ensures r==((mode & 0xf000u32)==0x8000u32 && 64<=length<=mapping::LIMIT)
{
    (mode&0xf000)==0x8000 && length>=64 && length<=mapping::LIMIT as i64
}
fn limit_index(count:usize)->(r:Option<usize>)
    ensures r.is_some()==(count<32),
            r.is_some() ==> r.unwrap() as int==count as int+1 && r.unwrap()<=32
{
    if count<32 {Some(count+1)} else {None}
}
// Linux x86_64 musl ABI: the two flags vary independently. The NOLOAD
// result serves both the actual new-image gate and the reported failure.
#[inline(always)]
pub(super) fn no_load(mode:i32)->(r:bool)
    ensures r==((mode&4i32)!=0)
{mode&4!=0}

#[inline(always)]
fn mode_global(mode:i32)->(r:bool)
    ensures r==((mode&256i32)!=0)
{mode&256!=0}

#[inline(always)]
fn visible(was_global:bool,mode:i32)->(r:bool)
    ensures r==(was_global || (mode&256i32)!=0),
        was_global ==> r,
        (mode&256i32)==0 ==> r==was_global
{was_global || mode_global(mode)}

#[inline(always)]
fn same_file(saved_dev:u64,saved_ino:u64,device:u64,inode:u64)->(r:bool)
    ensures r==(saved_dev==device && saved_ino==inode)
{saved_dev==device && saved_ino==inode}

// Only the new/private arm consults this gate. An already published
// device/inode match takes the existing-handle arm before reaching it.
#[inline(always)]
fn admit_private(mode:i32,count:usize,kind:u32,length:i64)->(r:bool)
    ensures r==((mode&4i32)==0 && count<32 &&
        (kind&0xf000u32)==0x8000u32 && 64<=length<=mapping::LIMIT)
{!no_load(mode) && limit_index(count).is_some() && acceptable(kind,length)}
}

unsafe fn ptr_at(index: usize) -> *mut Loaded {
    // No Rust references survive a constructor/visitor invocation.
    unsafe { (&raw mut IMAGES).cast::<Loaded>().add(index) }
}

pub(crate) unsafe fn get(index: usize) -> Option<Loaded> {
    let _guard = enter();
    if index >= unsafe { COUNT } {
        return None;
    }
    Some(unsafe { ptr_at(index).read() })
}
pub(crate) unsafe fn by_address(query: usize) -> Option<(usize, Loaded)> {
    let mut i = 0;
    while let Some(v) = unsafe { get(i) } {
        if v.image.image.owns(query, 1) {
            return Some((i, v));
        }
        i += 1;
    }
    None
}

pub(crate) unsafe fn handle(h: usize) -> Option<usize> {
    let _guard = enter();
    let mut i = 0;
    while i < unsafe { COUNT } {
        if unsafe { ptr_at(i) }.expose_provenance() == h {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub(crate) unsafe fn find_global(mut i: usize, w: layout::Span) -> usize {
    while let Some(v) = unsafe { get(i) } {
        if v.global {
            let value = unsafe { locate(&v.image, v.module, w) };
            if value != 0 {
                return value;
            }
        }
        i += 1;
    }
    0
}

// A handle sees exactly the recorded breadth-first closure. The publication
// limit is eight local objects per connected load; all published slots <32.
#[inline(never)]
pub(super) unsafe fn scope(index: usize) -> Option<([u8; 8], usize)> {
    let (mut order, mut end) = scope_append([u8::MAX; 8], 0, index)?;
    let mut cur = 0usize;
    while cur < end {
        let owner = unsafe { get(usize::from(*order.get(cur)?)) }?;
        (order, end) = scope_expand(order, end, &owner.children)?;
        cur += 1;
    }
    Some((order, end))
}
verus! {
spec fn in_prefix(a:[u8;8],n:int,x:int)->bool {exists|j:int|0<=j<n && #[trigger] a[j]==x}
spec fn prefix_preserved(a:[u8;8],b:[u8;8],n:int)->bool {forall|j:int|0<=j<n ==> #[trigger] b[j]==a[j]}
// Interpret the live prefix as a FIFO, not a set: a previously seen
// row retains its position; a new row can enter only at the tail.
spec fn enqueue(q:Seq<u8>,x:usize)->Option<Seq<u8>> {
    if q.len()>8 || x>=32 { None }
    else if q.contains(x as u8) { Some(q) }
    else if q.len()==8 { None }
    else { Some(q.push(x as u8)) }
}

fn scope_append(a:[u8;8],n:usize,x:usize)->(out:Option<([u8;8],usize)>)
    ensures
      out.is_some() ==> n<=out.unwrap().1<=8 && out.unwrap().1<=n+1 && x<32,
      out.is_some() ==> in_prefix(out.unwrap().0,out.unwrap().1 as int,x as int),
      out.is_some() ==> prefix_preserved(a,out.unwrap().0,n as int),
      out.is_some() ==> ((out.unwrap().1==n) == in_prefix(a,n as int,x as int)),
      n<=8 ==> enqueue(a@.take(n as int),x) ==
        (if out.is_some() { Some(out.unwrap().0@.take(out.unwrap().1 as int)) } else { None })
{
    if n>8 || x>=32{return None;}
    let mut i=0usize;while i<n
        invariant i<=n<=8,x<32,forall|j:int|0<=j<i ==> #[trigger] a[j]!=x
        decreases n-i
    {
        if a[i]==x as u8 {
            assert(a[i as int]==x);
            assert(in_prefix(a,n as int,x as int));
            assert(a@.take(n as int)[i as int]==x as u8);
            return Some((a,n));
        }
        i+=1;
    }
    assert(!a@.take(n as int).contains(x as u8)) by {
        if a@.take(n as int).contains(x as u8) {
            let j=choose|j:int| 0<=j<n && a@.take(n as int)[j]==x as u8;
            assert(a[j]!=x);
        }
    }
    if n==8{return None;}
    let mut b=a;b[n]=x as u8;assert(b[n as int]==x);assert(in_prefix(b,n as int+1,x as int));
    assert(prefix_preserved(a,b,n as int));assert(!in_prefix(a,n as int,x as int));
    assert(b@.take(n as int+1)=~=a@.take(n as int).push(x as u8));
    Some((b,n+1))
}

// Expands one actual recorded dependency row in DT_NEEDED order.
// The sentinel ends the row, and a full queue accepts only shared children.
spec fn children_fifo(q:Seq<u8>,children:Seq<u8>,i:int)->Option<Seq<u8>>
    decreases children.len() as int-i
{
    if i<0 || i>=children.len() || children[i]==u8::MAX { Some(q) }
    else if let Some(next)=enqueue(q,children[i] as usize) {
        children_fifo(next,children,i+1)
    } else { None }
}

#[inline(always)]
fn scope_expand(a:[u8;8],n:usize,children:&[u8;8])->(out:Option<([u8;8],usize)>)
    requires n<=8
    ensures children_fifo(a@.take(n as int),children@,0) ==
        (if out.is_some() { Some(out.unwrap().0@.take(out.unwrap().1 as int)) } else { None }),
        out.is_some() ==> n<=out.unwrap().1<=8 && prefix_preserved(a,out.unwrap().0,n as int)
{
    let mut order=a;
    let mut end=n;
    let mut i=0usize;
    while i<8
        invariant i<=8, n<=end<=8, prefix_preserved(a,order,n as int),
            children_fifo(a@.take(n as int),children@,0) ==
            children_fifo(order@.take(end as int),children@,i as int)
        decreases 8-i
    {
        let k=children[i];
        if k==u8::MAX {return Some((order,end));}
        let (next,len)=scope_append(order,end,k as usize)?;
        assert(prefix_preserved(a,next,n as int));
        order=next;
        end=len;
        i+=1;
    }
    Some((order,end))
}
}
unsafe fn promote(index: usize, mode: i32) -> usize {
    let Some((scope, n)) = (unsafe { scope(index) }) else {
        return 0;
    };
    for id in scope.iter().take(n) {
        let record = unsafe { ptr_at(usize::from(*id)) };
        unsafe {
            (*record).global = visible((*record).global, mode);
        }
    }
    unsafe { ptr_at(index) }.expose_provenance()
}

unsafe fn named(file: &[u8], mode: i32) -> Option<usize> {
    let mut i = 0;
    while let Some(v) = unsafe { get(i) } {
        let label = ptr::with_exposed_provenance(v.map.name);
        let soname = v.image.soname;
        if file == unsafe { CStr::from_ptr(label) }.to_bytes()
            || (soname != 0
                && file
                    == unsafe { CStr::from_ptr(ptr::with_exposed_provenance(soname)) }.to_bytes())
        {
            return Some(unsafe { promote(i, mode) });
        }
        i += 1;
    }
    None
}

unsafe fn acquire(
    fd: i32,
    start: usize,
    image: &mapping::Blueprint,
    original: &NativeStat,
    path: &[u8],
    mode: i32,
) -> Option<Loaded> {
    let reserve = layout::Span::at(start, 0, image.extent);
    if !unsafe { mapping::install(image, reserve, fd) } {
        return None;
    }
    let shape = unsafe { layout::describe(start, false, true) }?;
    let component = unsafe { tables::metadata(shape, false, true) }?;
    let name = unsafe { malloc(path.len()) }.cast::<u8>();
    if name.is_null() {
        return None;
    }
    unsafe {
        ptr::copy_nonoverlapping(path.as_ptr(), name, path.len());
    }
    Some(Loaded {
        module: 0,
        map: Map {
            base: start,
            name: name.expose_provenance(),
            dynamic: shape.dynamic.lo,
            prev: 0,
            next: 0,
        },
        image: component,
        device: original.dev,
        inode: original.ino,
        global: visible(false, mode),
        sequence: 0,
        extent: image.extent,
        children: [u8::MAX; 8],
    })
}

#[inline(never)]
unsafe fn prepare(fd: i32, original: &NativeStat, path: &[u8], mode: i32) -> Option<Loaded> {
    let length = original.size as usize;
    let ptr = unsafe { mmap(0, length, 1, 2, fd, 0) };
    if ptr == usize::MAX {
        return None;
    }
    let input = layout::Span::at(ptr, 0, length);
    let inspect = unsafe { mapping::inspect(input) };
    unsafe {
        munmap(ptr, length);
    }
    let plan = inspect?;
    let mut current = MaybeUninit::<NativeStat>::zeroed();
    if unsafe { fstat(fd, current.as_mut_ptr()) } != 0
        || unsafe { current.assume_init().size } != plan.length as i64
    {
        return None;
    }
    let start = unsafe { mmap(0, plan.extent, 0, 0x22, -1, 0) };
    if start == usize::MAX {
        return None;
    }
    let result = unsafe { acquire(fd, start, &plan, original, path, mode) };
    if result.is_none() {
        unsafe {
            munmap(start, plan.extent);
        }
    }
    result
}

unsafe fn ready(
    r: &mut Loaded,
    deps: &[tables::Module],
    tls_allowed: bool,
    ids: Option<&[usize; 8]>,
    filter: Option<&binding::StartupFilter>,
) -> bool {
    let Some(p) = (unsafe { ACTIVE }) else {
        return false;
    };
    let tls = r.image.image.tls;
    if tls.memory > 0 && !tls_allowed {
        return false;
    }
    let startup = ids.is_some();
    let module = if startup {
        r.module
    } else if tls.memory > 0 {
        unsafe { __velc_tls_next() }
    } else {
        0
    };
    if (tls.memory > 0 && module == 0)
        || !unsafe {
            relocs::relocate_plugin(
                &r.image, &p.app, &p.library, deps, module, startup, ids, filter,
            )
        }
    {
        return false;
    }
    if module != 0
        && !startup
        && !unsafe { __velc_tls_install(module, tls.start, tls.files, tls.memory, tls.align) }
    {
        return false;
    }
    r.module = module;
    true
}

#[inline(always)]
unsafe fn dispose(r: Loaded) {
    unsafe {
        free(ptr::with_exposed_provenance_mut(r.map.name));
        munmap(r.map.base, r.extent);
    }
}

// No map or descriptor enters the public list until the complete image
// has loaded, all required symbols were bound and RELRO became read-only.
unsafe fn insert(mut candidate: Loaded) -> usize {
    let i = unsafe { COUNT };
    let Some(after) = limit_index(i) else {
        unsafe { _Exit(127) }
    };
    let slot = unsafe { ptr_at(i) };
    let ptr = slot.expose_provenance();
    let prev = if i != 0 {
        unsafe { ptr_at(i - 1) }.expose_provenance()
    } else if unsafe { super::VDSO.base } != 0 {
        kernel()
    } else {
        lib()
    };
    candidate.map.prev = prev;
    unsafe {
        slot.write(candidate);
        (*ptr::with_exposed_provenance_mut::<Map>(prev)).next = ptr;
        COUNT = after;
    }
    i
}

unsafe fn initialize(i: usize) -> usize {
    let slot = unsafe { ptr_at(i) };
    let m = unsafe { (*slot).image };
    if !unsafe { bootstrap::hooks(m.image.text, m.initial, m.init_fn, false) } {
        unsafe { _Exit(127) }
    }
    // Nested loads can finish first; destruction is in reverse *completion*
    // order, not reverse lookup order.
    unsafe {
        let Some(serial) = limit_index(FINISHED) else {
            _Exit(127)
        };
        (*slot).sequence = serial;
        FINISHED = serial;
    }
    slot.expose_provenance()
}

verus! {
fn explicit_path(s:&[u8])->(r:bool)
    ensures r==(exists|i:int|0<=i<s.len() && #[trigger] s[i]==47u8)
{
    let mut i=0usize;
    while i<s.len()
        invariant i<=s.len(),forall|j:int|0<=j<i ==> #[trigger] s[j]!=47u8
        decreases s.len()-i
    {
        if s[i]==47 {return true;}
        i+=1;
    }
    false
}
}
#[allow(clippy::large_enum_variant)]
enum Opened {
    Existing(usize),
    Private(Loaded),
}

unsafe fn acquire_path(file: &CStr, mode: i32, sibling: bool) -> Option<Opened> {
    // A dependent basename may not point through a symlink to an unrelated
    // object. Explicit caller-provided paths retain their existing behavior.
    let fd = unsafe { open(file.as_ptr(), 0x80800 | if sibling { NOFOLLOW } else { 0 }) };
    if fd < 0 {
        return None;
    }
    let mut stat = MaybeUninit::<NativeStat>::zeroed();
    if unsafe { fstat(fd, stat.as_mut_ptr()) } != 0 {
        unsafe { close(fd) };
        return None;
    }
    let stat = unsafe { stat.assume_init() };
    let mut i = 0;
    while let Some(v) = unsafe { get(i) } {
        if same_file(v.device, v.inode, stat.dev, stat.ino) {
            unsafe { close(fd) };
            return Some(Opened::Existing(i));
        }
        i += 1;
    }
    let value = if admit_private(mode, i, stat.mode, stat.size) {
        unsafe { prepare(fd, &stat, file.to_bytes_with_nul(), mode) }
    } else {
        None
    };
    unsafe { close(fd) };
    value.map(Opened::Private)
}

verus! {
#[allow(clippy::manual_range_contains)]
fn path_limit(prefix:usize, base:usize)->(r:Option<usize>)
    ensures r.is_some()==(prefix>0 && 3<=base<=255 && prefix as int+base<=4095),
            r.is_some() ==> r.unwrap() as int==prefix as int+base+1 && r.unwrap()<=4096
{
    if prefix==0 || base<3 || base>255 || prefix>4095-base {None}
    else {Some(prefix+base+1)}
}
}

unsafe fn open_edge(root: &Loaded, path: &CStr, mode: i32) -> Option<Opened> {
    unsafe { sibling(root.image.local_dependency, path, mode) }
}
verus! {
// The exact assembled sibling path is prefix + basename + terminating NUL.
fn join_path(prefix:&[u8],name:&[u8],out:&mut[u8])
    requires prefix.len()+name.len()+1==old(out).len()
    ensures final(out).len()==old(out).len(),
        forall|j:int|0<=j<prefix.len() ==> #[trigger] final(out)@[j]==prefix@[j],
        forall|j:int|0<=j<name.len() ==> #[trigger] final(out)@[prefix.len()+j]==name@[j],
        final(out)@[final(out).len()-1]==0u8
{
    let mut i=0usize;
    while i<prefix.len()
        invariant i<=prefix.len(),out.len()==old(out).len(),prefix.len()+name.len()+1==out.len(),
            forall|j:int|0<=j<i ==> #[trigger] out@[j]==prefix@[j]
        decreases prefix.len()-i
    {
        let Some(a)=prefix.get(i) else{return;};let Some(b)=out.get_mut(i) else{return;};
        *b = *a;i+=1;
    }
    let mut k=0usize;
    while k<name.len()
        invariant k<=name.len(),out.len()==old(out).len(),prefix.len()+name.len()+1==out.len(),
            forall|j:int|0<=j<prefix.len() ==> #[trigger] out@[j]==prefix@[j],
            forall|j:int|0<=j<k ==> #[trigger] out@[prefix.len()+j]==name@[j]
        decreases name.len()-k
    {
        let Some(a)=name.get(k) else{return;};let Some(b)=out.get_mut(prefix.len()+k) else{return;};
        *b = *a;k+=1;
    }
    let end=out.len()-1;let Some(z)=out.get_mut(end) else{return;};*z=0;
}
}
#[inline(never)]
unsafe fn sibling(name_ptr: usize, path: &CStr, mode: i32) -> Option<Opened> {
    let label = unsafe { CStr::from_ptr(ptr::with_exposed_provenance(name_ptr)) };
    let path = path.to_bytes();
    let prefix = path.get(..path.iter().rposition(|&x| x == b'/')? + 1)?;
    let name = label.to_bytes();
    let total = path_limit(prefix.len(), name.len())?;
    let mut small = [0u8; 256];
    if let Some(dst) = small.get_mut(..total) {
        join_path(prefix, name, dst);
        return unsafe { acquire_path(CStr::from_ptr(dst.as_ptr().cast()), mode, true) };
    }
    // No borrowed pathname survives acquire_path: private mappings copy their
    // name and existing mappings keep their previously assigned name.
    let buffer = ptr::NonNull::new(unsafe { malloc(total) }.cast::<u8>())?;
    unsafe { ptr::write_bytes(buffer.as_ptr(), 0, total) };
    join_path(prefix, name, unsafe {
        core::slice::from_raw_parts_mut(buffer.as_ptr(), total)
    });
    let result = unsafe { acquire_path(CStr::from_ptr(buffer.as_ptr().cast()), mode, true) };
    unsafe { free(buffer.as_ptr().cast()) };
    result
}

verus! {
// Allocate private DSO TLS identifiers in ELF load order before relocating
// providers in reverse order. Zero means there is no available next slot.
fn startup_slot(next:usize,present:bool)->(r:Option<(usize,usize)>)
    ensures r.is_some()==(!present || 1<=next<=33),
        r.is_some() && !present ==> r.unwrap()==(0usize,next),
        r.is_some() && present ==> r.unwrap().0==next &&
            r.unwrap().1 as int==if next==33 {0int} else {next as int+1},
{
    if !present {Some((0,next))}
    else if next==0 || next>33 {None}
    else {Some((next,if next==33 {0}else{next+1}))}
}
// Empty non-TLS objects consume no module number. Equal-to-zero tracks a
// consumed last usable slot rather than a wrap to a new module.
#[allow(clippy::question_mark)] // Keep the fallible branch explicit for Verus.
fn startup_ids(mask:&[bool;8],used:usize,first:usize)->(r:Option<[usize;8]>)
    ensures
        r.is_some() ==> used<=8 &&
            (forall|i:int|0<=i<used ==> (#[trigger] r.unwrap()[i]!=0)==mask[i] &&
                (mask[i] ==> 1<=r.unwrap()[i]<=33)) &&
            (forall|i:int,j:int|0<=i<j<used && mask[i] && mask[j] ==>
                #[trigger] r.unwrap()[i]<#[trigger] r.unwrap()[j]),
{
    if used>8 {return None;}
    let mut ids=[0usize;8];let mut next=first;let mut i=0usize;
    while i<used
        invariant i<=used<=8,
            forall|j:int|0<=j<i ==> (#[trigger] ids[j]!=0)==mask[j] &&
                (mask[j] ==> 1<=ids[j]<=33 && (next==0 || ids[j]<next)),
            forall|j:int,k:int|0<=j<k<i && mask[j] && mask[k] ==>
                #[trigger] ids[j]<#[trigger] ids[k],
        decreases used-i
    {
        let Some((id,after))=startup_slot(next,mask[i]) else {return None;};
        ids[i]=id;next=after;i+=1;
    }
    Some(ids)
}
fn chain_capacity(published:usize, staged:usize, prior:usize)->(r:bool)
    ensures r==(0<staged && staged as int+prior<=8 && published as int+staged<=32)
{
    staged>0 && staged<=8 && prior<=8-staged && published<=32-staged
}
}

verus! {
fn edge_index(n:usize,i:usize,count:usize,old:usize)->(r:Option<usize>)
    ensures
        r.is_some() == (i<count && n as int+count<=32),
        r.is_some() && i as int+1<count ==> r.unwrap() as int==n as int+i+1 && n<r.unwrap()<32,
        r.is_some() && i as int+1==count ==> r.unwrap()==old
{
    if n>32 || count>32-n || i>=count {None}
    else if i+1<count {Some(n+i+1)} else {Some(old)}
}
}

// No dependency is observable before all of the new objects are relocated.
// On failure, this small staging buffer exclusively owns all new mappings.
// Previously loaded records are borrowed by value, never disposed.
struct Transaction {
    fresh: [Option<Loaded>; CHAIN],
}
// A bounded staging array is owned by this individual loader transaction,
// including nested dlopen from constructors. Keeping this data off the caller's
// stack also leaves room to resolve sibling paths on a 16 KiB pthread stack.
const _: () = {
    assert!(core::mem::align_of::<Transaction>() <= 16);
    assert!(core::mem::size_of::<Transaction>() == core::mem::size_of::<Option<Loaded>>() * CHAIN);
    assert!(core::mem::size_of::<Transaction>() <= 8192);
};
struct TxnStorage(ptr::NonNull<Transaction>);
impl TxnStorage {
    #[inline(never)]
    unsafe fn create() -> Option<Self> {
        let p = ptr::NonNull::new(
            unsafe { malloc(core::mem::size_of::<Transaction>()) }.cast::<Transaction>(),
        )?;
        let data = unsafe { (&raw mut (*p.as_ptr()).fresh).cast::<Option<Loaded>>() };
        for i in 0..CHAIN {
            unsafe { data.add(i).write(None) };
        }
        Some(Self(p))
    }
    #[inline(always)]
    unsafe fn active(&mut self) -> &mut Transaction {
        unsafe { self.0.as_mut() }
    }
}
impl Drop for TxnStorage {
    #[inline(always)]
    fn drop(&mut self) {
        unsafe {
            ptr::drop_in_place(self.0.as_ptr());
            free(self.0.as_ptr().cast());
        }
    }
}
impl Drop for Transaction {
    #[inline(always)]
    fn drop(&mut self) {
        for slot in self.fresh.iter_mut().rev() {
            if let Some(v) = slot.take() {
                unsafe { dispose(v) };
            }
        }
    }
}

pub(crate) unsafe fn open_local(file: *const c_char, mode: i32) -> Option<usize> {
    let _guard = enter();
    let path = unsafe { CStr::from_ptr(file) };
    if unsafe { EXITING } {
        return None;
    }
    if let Some(p) = unsafe { named(path.to_bytes(), mode) } {
        return Some(p);
    }
    if !explicit_path(path.to_bytes()) {
        return None;
    }
    let root = match unsafe { acquire_path(path, mode, false) }? {
        Opened::Existing(i) => return Some(unsafe { promote(i, mode) }),
        Opened::Private(x) => x,
    };
    unsafe { stage_chain(root, mode) }
}

// Runtime and startup share the local-chain ownership transaction. Ordinary
// dlopen initializes immediately. Startup only publishes; real constructor
// calls wait until the CRT initialized the executable thread and startup TLS.
unsafe fn stage_chain(root: Loaded, mode: i32) -> Option<usize> {
    let Some(mut storage) = (unsafe { TxnStorage::create() }) else {
        unsafe { dispose(root) };
        return None;
    };
    let tx = unsafe { storage.active() };
    tx.fresh[0] = Some(root);
    let mut used = 1usize;
    let mut first_old = NO_DEPENDENCY;
    let mut last = root;
    while last.image.local_dependency != 0 {
        if last.image.direct_count != 1 {
            // Reuse the root mapping but discard any transient private prefix.
            // No descriptor or initializer has been published at this point.
            let root = tx.fresh[0].take()?;
            drop(storage);
            return unsafe { runtime_forest(root, mode) };
        }
        if used == CHAIN {
            return None;
        }
        let label = unsafe { CStr::from_ptr(ptr::with_exposed_provenance(last.map.name)) };
        match unsafe { open_edge(&last, label, mode) }? {
            Opened::Existing(i) => {
                first_old = i;
                break;
            }
            Opened::Private(child) => {
                if tx
                    .fresh
                    .iter()
                    .take(used)
                    .flatten()
                    .any(|q| q.device == child.device && q.inode == child.inode)
                {
                    unsafe { dispose(child) };
                    return None;
                }
                let Some(slot) = tx.fresh.get_mut(used) else {
                    unsafe { dispose(child) };
                    return None;
                };
                *slot = Some(child);
                used += 1;
                last = child;
            }
        }
    }
    unsafe { finish_staged(tx, used, first_old, mode, false, None) }
}

// Ordinary dlopen retains its current one-child chain semantics. Startup
// may also arrive with validated breadth-first edges and an explicit
// dependency-first constructor schedule for multiple executable roots.
unsafe fn finish_staged(
    tx: &mut Transaction,
    used: usize,
    first_old: usize,
    mode: i32,
    startup: bool,
    order: Option<[usize; 8]>,
) -> Option<usize> {
    let n = unsafe { COUNT };
    let root = tx.fresh[0]?;
    // All module table copies are immutable metadata views, not mapping owners.
    let mut tables = [root.image; CHAIN];
    for (dst, slot) in tables.iter_mut().zip(tx.fresh.iter()).take(used) {
        *dst = slot.as_ref()?.image;
    }
    let mut old = 0usize;
    if first_old != NO_DEPENDENCY {
        let (scope, count) = unsafe { scope(first_old) }?;
        for &id in scope.iter().take(count) {
            let prior = unsafe { get(usize::from(id)) }?;
            *tables.get_mut(used + old)? = prior.image;
            old += 1;
        }
    }
    if !chain_capacity(n, used, old) {
        return None;
    }
    let total = used + old;
    let ids = if startup {
        let p = unsafe { ACTIVE }?;
        if n != 0 || old != 0 {
            return None;
        }
        let mut mask = [false; 8];
        for (m, bit) in tables.iter().zip(mask.iter_mut()).take(total) {
            let present = m.image.tls.memory != 0;
            if !unsafe { binding::disjoint_definitions(m, &p.library) }
                || !unsafe { binding::startup_tls_profile(m) }
            {
                return None;
            }
            *bit = present;
        }
        let ids = startup_ids(&mask, total, unsafe { __velc_tls_next() })?;
        for (slot, id) in tx.fresh.iter_mut().zip(ids.iter()).take(used) {
            slot.as_mut()?.module = *id;
        }
        Some(ids)
    } else {
        None
    };

    let filter = if startup {
        // At most one admitted dependency receives a short-lived summary.
        // Failure here is never a new startup rejection.
        tables
            .get(..total)
            .and_then(|scope| {
                scope
                    .iter()
                    .filter(|m| (128..=4096).contains(&m.count))
                    .max_by_key(|m| m.count)
            })
            .and_then(|m| unsafe { binding::build_startup_filter(m) })
    } else {
        None
    };
    for i in (0..used).rev() {
        let item = tx.fresh.get_mut(i)?.as_mut()?;
        if order.is_none() {
            let id = edge_index(n, i, used, first_old)?;
            if id != NO_DEPENDENCY {
                item.children[0] = u8::try_from(id).ok()?;
            }
        }
        if !unsafe {
            ready(
                item,
                if startup {
                    tables.get(..total)?
                } else {
                    tables.get(i + 1..total)?
                },
                startup || total == 1,
                ids.as_ref(),
                filter.as_ref(),
            )
        } {
            return None;
        }
    }
    if startup {
        let p = unsafe { ACTIVE }?;
        if !unsafe { relocs::relocate(&p.app, &p.library, tables.get(..used)?, filter.as_ref()) } {
            return None;
        }
        // No application callbacks or threads exist yet. All template pointer
        // relocations are final. Descriptor publication follows discovery order,
        // not the reverse order in which mapped providers were relocated.
        for slot in tx.fresh.iter().take(used) {
            let item = slot.as_ref()?;
            if item.module == 0 {
                continue;
            }
            let tls = item.image.image.tls;
            if !unsafe {
                __velc_tls_install(item.module, tls.start, tls.files, tls.memory, tls.align)
            } {
                // A descriptor published earlier points into this transaction.
                // Never unwind/drop those mappings before terminating startup.
                unsafe { _Exit(127) }
            }
        }
    }
    if first_old != NO_DEPENDENCY {
        unsafe { promote(first_old, mode) };
    }
    for slot in tx.fresh.iter_mut().take(used) {
        // The checked staging prefix is fully populated, and release reads have
        // no fallible operations once publication starts.
        let Some(item) = slot.take() else {
            unsafe { _Exit(127) }
        };
        unsafe { insert(item) };
    }
    if startup {
        // No application constructor has run; readiness failures terminate this
        // startup attempt, and cannot publish handles into a running process.
        unsafe {
            STARTUP_COUNT = used;
            // Keep an implicit reverse sequence only when it is exactly the
            // already validated schedule (the usual single linear chain).
            INIT_ORDER = order.filter(|a| {
                !a.iter()
                    .take(used)
                    .enumerate()
                    .all(|(j, &v)| next_initializer(used, j) == Some(v))
            });
        }
    } else {
        for i in (0..used).rev() {
            unsafe { initialize(n + i) };
        }
    }
    Some(unsafe { ptr_at(n) }.expose_provenance())
}

verus! {
fn kernel_link(bytes:&[u8;4096],n:usize)->(r:bool)
    ensures r==(0<n<4096 && bytes[n as int]==0 && forall|j:int|0<=j<n ==> #[trigger] bytes[j]!=0)
{
    if n==0 || n>=4096 || bytes[n]!=0 {return false;}
    let mut j=0usize;
    while j<n invariant 0<=j<=n<4096,forall|k:int|0<=k<j ==> #[trigger] bytes[k]!=0
        decreases n-j
    {if bytes[j]==0 {return false;}j+=1;}
    true
}
}
// Published only in single-threaded native startup, prior to executable entry.
static mut STARTUP_COUNT: usize = 0;
static mut APP_FINISH: usize = 0;
static mut INIT_ORDER: Option<[usize; 8]> = None;

verus! {
spec fn occurs(a:[usize;8],n:int,v:int)->bool {exists|j:int|0<=j<n && #[trigger] a[j]==v}
fn seen_before(a:&[usize;8],end:usize,value:usize)->(r:bool)
    requires end<=8
    ensures r==occurs(*a,end as int,value as int)
{
    let mut i=0usize;while i<end
        invariant i<=end<=8,forall|j:int|0<=j<i ==> #[trigger] a[j]!=value
        decreases end-i
    {if a[i]==value {return true;}i+=1;}false
}

spec fn prior_edges(order:[usize;8],pos:int,children:[usize;8])->bool {
  forall|k:int|0<=k<8 ==> #[trigger] children[k]==usize::MAX || occurs(order,pos,children[k] as int)
}
fn prior_row(order:&[usize;8],pos:usize,children:&[usize;8])->(r:bool)
    requires pos<=8
    ensures r==prior_edges(*order,pos as int,*children)
{
    let mut k=0usize;while k<8
       invariant k<=8,pos<=8,forall|j:int|0<=j<k ==> #[trigger] children[j]==usize::MAX || occurs(*order,pos as int,children[j] as int)
       decreases 8-k
    {let v=children[k];if v!=usize::MAX && !seen_before(order,pos,v){return false;}k+=1;}true
}
fn acceptable_order(order:&[usize;8],edge:&[[usize;8];8],count:usize)->(r:bool)
    ensures r ==> 0<count<=8 &&
        (forall|j:int|0<=j<count ==> #[trigger] order[j]<count) &&
        (forall|i:int,j:int|0<=i<j<count ==> #[trigger] order[i]!=#[trigger] order[j]) &&
        (forall|i:int|0<=i<count ==> #[trigger] occurs(*order,count as int,i)) &&
        (forall|j:int|0<=j<count ==> #[trigger] prior_edges(*order,j,edge[order[j] as int]))
{
    if count==0 || count>8{return false;}
    let mut i=0usize;while i<count
       invariant i<=count<=8,
        forall|j:int|0<=j<i ==> #[trigger] order[j]<count,
        forall|j:int,k:int|0<=j<k<i ==> #[trigger] order[j]!=#[trigger] order[k],
        forall|j:int|0<=j<i ==> #[trigger] prior_edges(*order,j,edge[order[j] as int]),
        forall|j:int|0<=j<i ==> #[trigger] occurs(*order,count as int,j),
       decreases count-i
    {let item=order[i];if item>=count || seen_before(order,i,item) || !seen_before(order,count,i){return false;}
     if !prior_row(order,i,&edge[item]){return false;}i+=1;}true
}
}

// Iterative postorder, preserving the link editor's per-DSO DT_NEEDED order.
fn forest_order(
    edges: &[[usize; 8]; 8],
    roots: &[usize; 8],
    nr: usize,
    num: usize,
) -> Option<[usize; 8]> {
    let mut out = [NO_DEPENDENCY; 8];
    let mut nout = 0usize;
    let mut state = [0u8; 8];
    let mut path = [(0usize, 0usize); 8];
    for &root in roots.get(..nr)? {
        if *state.get(root)? == 2 {
            continue;
        }
        path[0] = (root, 0);
        *state.get_mut(root)? = 1;
        let mut n = 1usize;
        while n != 0 {
            let (id, k) = *path.get(n - 1)?;
            if id >= num {
                return None;
            }
            let ch = edges.get(id)?.get(k).copied().unwrap_or(NO_DEPENDENCY);
            if ch == NO_DEPENDENCY {
                *state.get_mut(id)? = 2;
                *out.get_mut(nout)? = id;
                nout += 1;
                n -= 1;
            } else {
                path.get_mut(n - 1)?.1 += 1;
                match *state.get(ch)? {
                    2 => {}
                    0 => {
                        *path.get_mut(n)? = (ch, 0);
                        n += 1;
                        *state.get_mut(ch)? = 1;
                    }
                    _ => return None,
                }
            }
        }
    }
    if nout == num && acceptable_order(&out, edges, num) {
        Some(out)
    } else {
        None
    }
}

unsafe fn add_owned(tx: &mut Transaction, count: &mut usize, opened: Opened) -> Option<usize> {
    let Opened::Private(owned) = opened else {
        return None;
    };
    for (i, p) in tx.fresh.iter().take(*count).enumerate() {
        if p.is_some_and(|r| r.device == owned.device && r.inode == owned.inode) {
            unsafe { dispose(owned) };
            return Some(i);
        }
    }
    let Some(slot) = tx.fresh.get_mut(*count) else {
        unsafe { dispose(owned) };
        return None;
    };
    let i = *count;
    *slot = Some(owned);
    *count += 1;
    Some(i)
}

// Select actual published versus staged indices without unchecked subtraction.
verus! {
fn staged_index(id:usize,base:usize,used:usize)->(r:Option<usize>)
    ensures r.is_some()==(base<=id && (id as int)<base as int+used),
        r.is_some() ==> base as int+r.unwrap()==id && r.unwrap()<used
{
    if id<base{return None;}
    let d=id-base;if d<used {Some(d)}else{None}
}
fn runtime_id(base:usize,local:usize)->(r:Option<usize>)
    ensures r.is_some()==(base as int+local<32),
        r.is_some() ==> r.unwrap() as int==base as int+local && r.unwrap()<32
{if base>=32 || local>=32-base{None}else{Some(base+local)}}
}

verus! {
spec fn contains32(ids:[u8;32],n:int,key:u8)->bool {exists|i:int|0<=i<n && #[trigger] ids[i]==key}
// Existing binding priority is immutable. A previously unseen module is
// appended at the exact previous length, including the last usable slot.
fn lookup_append(ids:[u8;32],n:usize,key:u8)->(r:Option<([u8;32],usize)>)
    ensures
      r.is_some() ==> n<=r.unwrap().1<=32 && key<32,
      r.is_some() ==> (forall|i:int|0<=i<n ==> #[trigger] r.unwrap().0[i]==ids[i]),
      r.is_some() && contains32(ids,n as int,key) ==> r.unwrap()==(ids,n),
      r.is_some() && !contains32(ids,n as int,key) ==> r.unwrap().1==n+1 && r.unwrap().0[n as int]==key,
      n<=32 && key<32 ==> (r.is_some()==(n<32 || contains32(ids,n as int,key)))
{
    if n>32 || key>=32{return None;}
    let mut i=0usize;
    while i<n invariant i<=n<=32,key<32,forall|j:int|0<=j<i ==> #[trigger] ids[j]!=key
        decreases n-i
    {
        if ids[i]==key{assert(contains32(ids,n as int,key));return Some((ids,n));}
        i+=1;
    }
    assert(!contains32(ids,n as int,key));
    if n==32{return None;}
    let mut out=ids;out[n]=key;Some((out,n+1))
}
}
// The symbol lookup slice is one allocation, not an 8–24 KiB caller stack
// frame. Its initialized prefix contains only immutable module metadata;
// ownership of each mapped object is kept in the original transaction.
struct GroupTables(ptr::NonNull<tables::Module>, usize);
impl GroupTables {
    fn new() -> Option<Self> {
        let p = ptr::NonNull::new(
            unsafe { malloc(MAX * core::mem::size_of::<tables::Module>()) }.cast(),
        )?;
        Some(Self(p, 0))
    }
    fn push(&mut self, v: tables::Module) -> Option<()> {
        let next = limit_index(self.1)?;
        unsafe { self.0.as_ptr().add(self.1).write(v) };
        self.1 = next;
        Some(())
    }
    fn as_slice(&self) -> &[tables::Module] {
        unsafe { core::slice::from_raw_parts(self.0.as_ptr(), self.1) }
    }
}
impl Drop for GroupTables {
    #[inline(always)]
    fn drop(&mut self) {
        unsafe {
            free(self.0.as_ptr().cast());
        }
    }
}
#[inline(never)]
unsafe fn runtime_forest(root: Loaded, mode: i32) -> Option<usize> {
    let Some(mut storage) = (unsafe { TxnStorage::create() }) else {
        unsafe { dispose(root) };
        return None;
    };
    let tx = unsafe { storage.active() };
    tx.fresh[0] = Some(root);
    let base = unsafe { COUNT };
    let mut num = 1usize;
    let (mut queue, mut end) = scope_append([u8::MAX; 8], 0, base)?;
    let mut edges = [[NO_DEPENDENCY; 8]; 8];
    let mut cursor = 0usize;
    while cursor < end {
        let id = usize::from(*queue.get(cursor)?);
        if let Some(i) = staged_index(id, base, num) {
            let parent = tx.fresh.get(i)?.as_ref().copied()?;
            let path = unsafe { CStr::from_ptr(ptr::with_exposed_provenance(parent.map.name)) };
            let mut new_edges = 0usize;
            for (k, &target) in parent
                .image
                .direct
                .get(..parent.image.direct_count)?
                .iter()
                .enumerate()
            {
                let acquired = unsafe { sibling(target, path, mode) }?;
                let child = match acquired {
                    Opened::Existing(v) => v,
                    x @ Opened::Private(_) => {
                        let local = unsafe { add_owned(tx, &mut num, x) }?;
                        *edges.get_mut(i)?.get_mut(new_edges)? = local;
                        new_edges += 1;
                        runtime_id(base, local)?
                    }
                };
                *tx.fresh.get_mut(i)?.as_mut()?.children.get_mut(k)? = u8::try_from(child).ok()?;
                (queue, end) = scope_append(queue, end, child)?;
            }
        } else {
            let old = unsafe { get(id) }?;
            for &child in &old.children {
                if child == u8::MAX {
                    break;
                }
                (queue, end) = scope_append(queue, end, child.into())?;
            }
        }
        cursor += 1;
    }
    let mut roots = [NO_DEPENDENCY; 8];
    roots[0] = 0;
    let schedule = forest_order(&edges, &roots, 1, num)?;
    let active = unsafe { ACTIVE }?;
    let mut ids = [u8::MAX; 32];
    let mut len = 0usize;
    for i in 0..base {
        let old = unsafe { get(i) }?;
        if old.global {
            (ids, len) = lookup_append(ids, len, u8::try_from(i).ok()?)?;
        }
    }
    for &k in queue.get(..end)? {
        (ids, len) = lookup_append(ids, len, k)?;
    }
    let mut lookup = GroupTables::new()?;
    for &k in ids.get(..len)? {
        let id = usize::from(k);
        if let Some(i) = staged_index(id, base, num) {
            let node = tx.fresh.get(i)?.as_ref()?;
            if node.image.image.tls.memory != 0
                || !unsafe { binding::disjoint_definitions(&node.image, &active.library) }
            {
                return None;
            }
            lookup.push(node.image)?;
        } else {
            lookup.push(unsafe { get(id) }?.image)?;
        }
    }
    for &i in schedule.get(..num)? {
        let item = tx.fresh.get(i)?.as_ref()?;
        // The true flag selects full group lookup in relocation; unlike startup
        // no executable relocation or TLS installation happens on this route.
        if !unsafe {
            relocs::relocate_plugin(
                &item.image,
                &active.app,
                &active.library,
                lookup.as_slice(),
                0,
                true,
                None,
                None,
            )
        } {
            return None;
        }
    }
    drop(lookup);
    for slot in tx.fresh.iter_mut().take(num) {
        let Some(v) = slot.take() else {
            unsafe { _Exit(127) }
        };
        unsafe { insert(v) };
    }
    if mode_global(mode) {
        unsafe { promote(base, mode) };
    }
    // A constructor may reenter dlopen; all records are now fully relocated.
    for &i in schedule.iter().take(num) {
        unsafe { initialize(base + i) };
    }
    Some(unsafe { ptr_at(base) }.expose_provenance())
}
unsafe fn startup_forest(names: &[usize; 8], nr: usize, path: &CStr) -> Option<usize> {
    if !(1..=8).contains(&nr) {
        return None;
    }
    let mut storage = unsafe { TxnStorage::create() }?;
    let tx = unsafe { storage.active() };
    let mut num = 0usize;
    let mut roots = [NO_DEPENDENCY; 8];
    let mut edges = [[NO_DEPENDENCY; 8]; 8];
    for (dst, &name) in roots.iter_mut().zip(names.iter()).take(nr) {
        *dst = unsafe { add_owned(tx, &mut num, sibling(name, path, 0x102)?) }?;
    }
    let mut i = 0usize;
    while i < num {
        let parent = tx.fresh.get(i)?.as_ref().copied()?;
        let path = unsafe { CStr::from_ptr(ptr::with_exposed_provenance(parent.map.name)) };
        for (k, &target) in parent
            .image
            .direct
            .get(..parent.image.direct_count)?
            .iter()
            .enumerate()
        {
            let opened = unsafe { sibling(target, path, 0x102) }?;
            let id = unsafe { add_owned(tx, &mut num, opened) }?;
            *edges.get_mut(i)?.get_mut(k)? = id;
            *tx.fresh.get_mut(i)?.as_mut()?.children.get_mut(k)? = u8::try_from(id).ok()?;
        }
        i += 1;
    }
    let schedule = forest_order(&edges, &roots, nr, num)?;
    unsafe { finish_staged(tx, num, NO_DEPENDENCY, 0x102, true, Some(schedule)) }
}

pub(crate) unsafe fn startup_chain(names: &[usize; 8], count: usize) -> Option<usize> {
    let name = names[0];
    if name == 0 || unsafe { COUNT } != 0 {
        return None;
    }
    let mut bytes = [0u8; 4096];
    unsafe extern "C" {
        fn readlink(p: *const c_char, b: *mut c_char, n: usize) -> isize;
    }
    let n = unsafe {
        readlink(
            c"/proc/self/exe".as_ptr(),
            bytes.as_mut_ptr().cast(),
            bytes.len(),
        )
    };
    if n <= 0 || n as usize >= bytes.len() {
        return None;
    }
    // readlink leaves the terminating byte untouched in the zeroed array.
    if !kernel_link(&bytes, n as usize) {
        return None;
    }
    let path = unsafe { CStr::from_ptr(bytes.as_ptr().cast()) };
    unsafe { startup_forest(names, count, path) }
}

verus! {
fn next_initializer(count:usize,completed:usize)->(r:Option<usize>)
    ensures r.is_some()==(0<count<=8 && completed<count),
        r.is_some() ==> r.unwrap()<count && r.unwrap() as int + completed as int + 1 == count
{if count<=8 && completed<count {Some(count-completed-1)}else{None}}
}
pub(crate) unsafe fn startup_constructors() {
    let total = unsafe { STARTUP_COUNT };
    for done in 0..total {
        let chosen = match unsafe { INIT_ORDER } {
            Some(a) => a.get(done).copied(),
            None => next_initializer(total, done),
        };
        let Some(i) = chosen else {
            unsafe { _Exit(127) }
        };
        unsafe {
            initialize(i);
        }
    }
}
pub(crate) unsafe fn mark_app() {
    if unsafe { STARTUP_COUNT } > 0 {
        unsafe { APP_FINISH = FINISHED };
    }
}
pub(crate) unsafe fn fini_mark() -> usize {
    unsafe { APP_FINISH }
}
pub(crate) unsafe fn shutdown(stop: usize) {
    let _guard = enter();
    unsafe {
        EXITING = true;
    }
    loop {
        let which = unsafe { FINISHED };
        if which <= stop {
            return;
        }
        unsafe {
            FINISHED = which - 1;
        }
        let mut i = 0;
        while let Some(v) = unsafe { get(i) } {
            if v.sequence == which {
                let m = v.image;
                if !unsafe { bootstrap::hooks(m.image.text, m.finalizers, m.fini_fn, true) } {
                    unsafe { _Exit(127) }
                }
                break;
            }
            i += 1;
        }
    }
}

// A constructor may call dlopen again on this same thread. Other
// threads observe complete descriptors only. Do not expose mutable Rust
// references to the store across callbacks. No cancellation is supported.
use core::sync::atomic::{AtomicUsize, Ordering};
core::arch::global_asm!(".hidden __velc_loader_writer");
#[unsafe(export_name = "__velc_loader_writer")]
static WRITER: AtomicUsize = AtomicUsize::new(0);
struct Guard(bool);
impl Drop for Guard {
    #[inline(always)]
    fn drop(&mut self) {
        if self.0 {
            WRITER.store(0, Ordering::Release);
        }
    }
}
fn enter() -> Guard {
    let me: usize;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("mov {},fs:[0]",out(reg)me,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            me = crate::arch::thread_record() as _;
        }
    }
    loop {
        match WRITER.compare_exchange(0, me, Ordering::Acquire, Ordering::Relaxed) {
            Ok(_) => return Guard(true),
            Err(owner) if owner == me => return Guard(false),
            Err(_) => unsafe {
                #[cfg(target_arch = "x86_64")]
                core::arch::asm!("syscall",inlateout("rax")24usize=>_,lateout("rcx")_,lateout("r11")_,options(nostack));
                #[cfg(target_arch = "aarch64")]
                {
                    let _ =
                        crate::arch::syscall(crate::arch::Word::word(24usize), 0, 0, 0, 0, 0, 0);
                }
            },
        }
    }
}

pub(crate) unsafe fn locate(m: &tables::Module, module: usize, w: layout::Span) -> usize {
    let symbol = unsafe { binding::exported_from(m, w) };
    if symbol != 0 || module == 0 {
        return symbol;
    }
    let Some((_, offset)) = (unsafe { binding::tls_export(m, w) }) else {
        return 0;
    };
    unsafe { __tls_get_addr([module, offset].as_ptr()) }
}
pub(crate) unsafe fn tls_base(module: usize) -> *mut u8 {
    if module == 0 {
        ptr::null_mut()
    } else {
        ptr::with_exposed_provenance_mut(unsafe { __tls_get_addr([module, 0].as_ptr()) })
    }
}
