//! Runtime loads are serialized by the owning thread. Metadata belongs
//! to the process until exit. A handle points to the matching link_map
//! prefix; even after dlclose it must not be recycled under musl rules.
//!
//! Verus proves that every image, name and count that is used here was checked
//! before: a record is `valid` when it is made, and only valid records are
//! published. The table of the published ones is a `static mut`, which the
//! verifier does not support, so the functions of `registry` state that.
use super::super::shelf::Shelf;
use super::super::space::Space;
#[cfg(verus_keep_ghost)]
use super::super::state::cstring;
use super::super::state::{self, NativeStat};
use super::super::{binding, bootstrap, layout, mapping, relocs, tables};
use super::Map;
use layout::Span;
use mapping::Lease;
use state::NameLease;
use tables::Module;
use vstd::prelude::*;
#[path = "registry.rs"]
pub(crate) mod registry;
use registry::{active, count, enter, get, handle_of};

verus! {

/// What the loader knows of an image.
#[repr(C)]
#[derive(Clone, Copy)]
#[allow(dead_code)] // The ghost fields.
pub struct Loaded {
    pub map: Map,
    pub module: usize,
    pub image: Module,
    pub device: u64,
    pub inode: u64,
    pub global: bool,
    pub sequence: usize,
    pub extent: usize,
    pub children: [u8; 8],
    /// Where the name is, and its zero byte.
    pub label: Tracked<&'static Space>,
    pub end: Ghost<usize>,
}

impl Loaded {
    pub open spec fn valid(self) -> bool {
        &&& self.image.valid() && self.map.base == self.image.image.base
        &&& 0 < self.map.name <= self.end@ < usize::MAX
        &&& self.label@.text(self.map.name as int, self.end@ + 1) && self.label@.byte(self.end@) == 0
    }

    pub fn name(&self) -> (r: &'static [u8])
        requires self.valid(),
        ensures cstring(r@),
    {
        let end = self.end;
        state::text(self.map.name, self.label, end)
    }
}

/// The duty to give the memory of a record back, or to publish it.
#[allow(dead_code)] // Ghost code.
pub tracked struct Duty {
    pub tracked image: Lease,
    pub tracked name: NameLease,
}

impl Duty {
    pub open spec fn fits(self, x: Loaded) -> bool {
        &&& self.image.at() == x.map.base && self.image.len() == x.extent
        &&& self.name.at() == x.map.name
    }
}

/// A record that nobody else knows.
pub struct Fresh {
    pub record: Loaded,
    pub duty: Tracked<Duty>,
}

impl Fresh {
    pub open spec fn valid(self) -> bool {
        self.record.valid() && self.duty@.fits(self.record)
    }
}

pub(super) const CHAIN: usize = 8;
const MAX: usize = 32;
pub(crate) const NO_DEPENDENCY: usize = usize::MAX;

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

pub(crate) fn by_address(query: usize) -> (r: Option<(usize, Loaded)>)
    ensures r is Some ==> r.unwrap().0 < 32 && r.unwrap().1.valid(),
{
    let mut i = 0usize;
    while let Some(v) = get(i)
        invariant i <= MAX,
        decreases MAX - i,
    {
        if v.image.image.owns(query, 1) { return Some((i, v)); }
        i += 1;
    }
    None
}

pub(crate) fn handle(h: usize) -> Option<usize> {
    let _guard = enter();
    let n = count();
    let mut i = 0usize;
    while i < n
        invariant n <= MAX,
        decreases n - i,
    {
        if handle_of(i) == h { return Some(i); }
        i += 1;
    }
    None
}

pub(crate) fn find_global(from: usize, w: Span) -> usize
    requires w.fixed(),
{
    let mut i = from;
    while let Some(v) = get(i)
        invariant w.fixed(),
        decreases MAX - i,
    {
        if v.global {
            let value = locate(&v.image, v.module, w);
            if value != 0 { return value; }
        }
        i += 1;
    }
    0
}

// A handle sees exactly the recorded breadth-first closure. The publication
// limit is eight local objects per connected load; all published slots <32.
#[inline(never)]
pub(super) fn scope(index: usize) -> (r: Option<([u8; 8], usize)>)
    ensures r is Some ==> r.unwrap().1 <= 8,
{
    let (mut order, mut end) = scope_append([u8::MAX; 8], 0, index)?;
    let mut cur = 0usize;
    while cur < end && cur < 8
        invariant cur <= end <= 8,
        decreases 8 - cur,
    {
        let owner = get(order[cur] as usize)?;
        let (next, len) = scope_expand(order, end, &owner.children)?;
        order = next;
        end = len;
        cur += 1;
    }
    Some((order, end))
}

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

fn promote(index: usize, mode: i32) -> usize {
    let Some((all, n)) = scope(index) else { return 0; };
    let mut i = 0usize;
    while i < n && i < 8
        invariant n <= 8,
        decreases n - i,
    {
        registry::share(all[i] as usize, mode_global(mode));
        i += 1;
    }
    handle_of(index)
}

fn same_text(a: &[u8], b: &[u8]) -> (r: bool)
    ensures r == (a@ == b@),
{
    if a.len() != b.len() { return false; }
    let mut i = 0usize;
    while i < a.len()
        invariant i <= a.len(), a.len() == b.len(), forall|j: int| 0 <= j < i ==> #[trigger] a@[j] == b@[j],
        decreases a.len() - i,
    {
        if a[i] != b[i] { return false; }
        i += 1;
    }
    proof { assert(a@ =~= b@); }
    true
}

fn named(file: &[u8], mode: i32) -> Option<usize> {
    let mut i = 0usize;
    while let Some(v) = get(i)
        decreases MAX - i,
    {
        if same_text(file, v.name()) || (v.image.soname != 0 && same_text(file, v.image.string(v.image.soname))) {
            return Some(promote(i, mode));
        }
        i += 1;
    }
    None
}

/// Map an open file and read its tables. Nothing stays mapped after a failure.
#[inline(never)]
fn prepare(fd: i32, original: &NativeStat, path: &[u8], mode: i32) -> (r: Option<Fresh>)
    requires cstring(path@), 64 <= original.size <= mapping::LIMIT,
    ensures r is Some ==> r.unwrap().valid(),
{
    let plan = mapping::plan(fd, original.size as usize)?;
    // The file may have changed since it was looked at first.
    let now = state::status(fd)?;
    if now.size != plan.length as i64 { return None; }
    let placed = mapping::place(&plan, fd)?;
    let module = placed.module;
    let Tracked(image) = placed.lease;
    let base = module.image.base;
    let (name, label, end, Tracked(own)) = state::keep_name(path);
    if name == 0 {
        // SAFETY: the tables of the image are gone.
        unsafe { mapping::give_up(base, plan.extent, Tracked(image)) };
        return None;
    }
    let record = Loaded {
        module: 0,
        map: Map { base, name, dynamic: module.image.dynamic.lo, next: 0, prev: 0 },
        image: module,
        device: original.dev,
        inode: original.ino,
        global: visible(false, mode),
        sequence: 0,
        extent: plan.extent,
        children: [u8::MAX; 8],
        label,
        end,
    };
    Some(Fresh { record, duty: Tracked(Duty { image, name: own }) })
}

/// Unmap an image that was never published.
fn dispose(x: Fresh)
    requires x.valid(),
{
    let record = x.record;
    let Tracked(duty) = x.duty;
    let tracked Duty { image, name } = duty;
    // SAFETY: the record was the only one, and copies of its tables live only
    // in arrays that are given up before.
    unsafe {
        state::free_name(record.map.name, Tracked(name));
        mapping::give_up(record.map.base, record.extent, Tracked(image));
    }
}

/// Relocate an image, and announce its thread-local data if this load did not
/// give out the numbers itself. The number of its module, or None.
#[allow(clippy::too_many_arguments)]
fn ready(r: &Loaded, deps: &[Module], tls_allowed: bool, ids: Option<&[usize; 8]>, filter: Option<&binding::StartupFilter>)
    -> Option<usize>
    requires
        r.valid(), forall|j: int| 0 <= j < deps.len() ==> #[trigger] deps[j].tables_valid(),
        filter is Some ==> filter.unwrap().among(deps),
{
    let p = active()?;
    let local = r.image.image.tls.memory > 0;
    if local && !tls_allowed { return None; }
    let startup = ids.is_some();
    let module = if startup { r.module } else if local { state::next_tls() } else { 0 };
    if local && module == 0 { return None; }
    if !relocs::relocate_plugin(&r.image, &p.app, &p.library, deps, module, startup, ids, filter) { return None; }
    if module != 0 && !startup && !state::install_tls(module, &r.image.image) { return None; }
    Some(module)
}

fn initialize(i: usize) -> usize {
    if let Some(v) = get(i) {
        let m = v.image;
        if !bootstrap::hooks(m.image.text, m.initial, m.init_fn, false) { state::give_up_process(); }
        // Nested loads can finish first; destruction is in reverse *completion*
        // order, not reverse lookup order.
        registry::complete(i);
        return handle_of(i);
    }
    0
}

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

#[allow(clippy::large_enum_variant)]
enum Opened {
    Existing(usize),
    Private(Fresh),
}

impl Opened {
    spec fn valid(self) -> bool {
        match self {
            Opened::Existing(i) => i < 32,
            Opened::Private(x) => x.valid(),
        }
    }
}

/// Open a file, or find the image that was made of it. A dependent name may
/// not point through a link to an unrelated object: `strict`.
fn acquire_path(file: &[u8], mode: i32, strict: bool) -> (r: Option<Opened>)
    requires cstring(file@),
    ensures r is Some ==> r.unwrap().valid(),
{
    let fd = state::open_file(file, strict);
    if fd < 0 { return None; }
    let r = match state::status(fd) {
        Some(info) => of_file(fd, &info, file, mode),
        None => None,
    };
    state::close_file(fd);
    r
}

fn of_file(fd: i32, info: &NativeStat, file: &[u8], mode: i32) -> (r: Option<Opened>)
    requires cstring(file@),
    ensures r is Some ==> r.unwrap().valid(),
{
    let mut i = 0usize;
    while let Some(v) = get(i)
        decreases MAX - i,
    {
        if same_file(v.device, v.inode, info.dev, info.ino) { return Some(Opened::Existing(i)); }
        i += 1;
    }
    if !admit_private(mode, i, info.mode, info.size) { return None; }
    let fresh = prepare(fd, info, file, mode)?;
    Some(Opened::Private(fresh))
}

#[allow(clippy::manual_range_contains)]
fn path_limit(prefix:usize, base:usize)->(r:Option<usize>)
    ensures r.is_some()==(prefix>0 && 3<=base<=255 && prefix as int+base<=4095),
            r.is_some() ==> r.unwrap() as int==prefix as int+base+1 && r.unwrap()<=4096
{
    if prefix==0 || base<3 || base>255 || prefix>4095-base {None}
    else {Some(prefix+base+1)}
}

/// The bytes up to the last slash, with it.
fn directory(path: &[u8]) -> (r: usize)
    ensures r <= path.len(), r > 0 ==> path@[r - 1] == 47u8,
        forall|j: int| r <= j < path.len() ==> #[trigger] path@[j] != 47u8,
{
    let mut i = path.len();
    while i > 0
        invariant i <= path.len(), forall|j: int| i <= j < path.len() ==> #[trigger] path@[j] != 47u8,
        decreases i,
    {
        if path[i - 1] == 47 { return i; }
        i -= 1;
    }
    0
}

/// Add the first `n` bytes to a list.
fn append(out: &mut Shelf<u8>, bytes: &[u8], n: usize) -> (r: bool)
    requires n <= bytes.len(),
    ensures r ==> final(out).list() == old(out).list() + bytes@.take(n as int),
{
    let mut i = 0usize;
    proof { assert(out.list() + bytes@.take(0) =~= out.list()); }
    while i < n
        invariant i <= n <= bytes.len(), out.list() == old(out).list() + bytes@.take(i as int),
        decreases n - i,
    {
        let Some(b) = bytes.get(i) else { return false; };
        if !out.push(*b) { return false; }
        proof { assert(old(out).list() + bytes@.take(i + 1) =~= (old(out).list() + bytes@.take(i as int)).push(bytes@[i as int])); }
        i += 1;
    }
    true
}

/// Open the file with this name in the directory of `path`.
#[inline(never)]
fn sibling(name: &[u8], path: &[u8], mode: i32) -> (r: Option<Opened>)
    requires cstring(name@), cstring(path@),
    ensures r is Some ==> r.unwrap().valid(),
{
    let cut = directory(path);
    let total = path_limit(cut, name.len() - 1)?;
    // SAFETY: a zero byte is a byte.
    let mut whole = unsafe { Shelf::<u8>::fresh(total) };
    let r = if append(&mut whole, path, cut) && append(&mut whole, name, name.len()) {
        proof {
            assert(path@.take(cut as int)[cut - 1] == 47u8);
            assert(whole.list() =~= path@.take(cut as int) + name@);
            assert(whole.list().skip(0) =~= whole.list());
            assert forall|i: int| 0 <= i < whole.list().len() - 1 implies #[trigger] whole.list()[i] != 0 by {
                if i < cut { assert(path@[i] != 0); } else { assert(name@[i - cut] != 0); }
            };
        }
        // No borrowed pathname survives acquire_path: private mappings copy
        // their name and existing mappings keep their previously assigned name.
        acquire_path(whole.rest(0), mode, true)
    } else {
        None
    };
    state::discard(whole);
    r
}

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
fn edge_index(n:usize,i:usize,count:usize,old:usize)->(r:Option<usize>)
    ensures
        r.is_some() == (i<count && n as int+count<=32),
        r.is_some() && i as int+1<count ==> r.unwrap() as int==n as int+i+1 && n<r.unwrap()<32,
        r.is_some() && i as int+1==count ==> r.unwrap()==old
{
    if n>32 || count>32-n || i>=count {None}
    else if i+1<count {Some(n+i+1)} else {Some(old)}
}

/// The records of one load. Nothing of them is observable before all of the
/// new objects are relocated, and until then only they own the new mappings.
/// They are kept off the stack of the caller, which can be 16 KiB.
#[allow(dead_code)] // The ghost field.
struct Stage {
    list: Shelf<Loaded>,
    duties: Tracked<vstd::map::Map<int, Duty>>,
}

impl Stage {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.list.list().len() <= CHAIN
        &&& forall|i: int| 0 <= i < self.list.list().len() ==> {
            &&& (#[trigger] self.list.list()[i]).valid() && self.duties@.dom().contains(i)
            &&& self.duties@[i].fits(self.list.list()[i])
        }
    }

    closed spec fn len(self) -> int { self.list.list().len() as int }

    fn new() -> (r: Self)
        ensures r.len() == 0,
    {
        // SAFETY: a record is integers and flags.
        let list = unsafe { Shelf::<Loaded>::fresh(CHAIN) };
        Self { list, duties: Tracked(vstd::map::Map::tracked_empty()) }
    }

    fn used(&self) -> (n: usize)
        ensures n == self.len(), n <= CHAIN,
    {
        proof { use_type_invariant(self); }
        self.list.len()
    }

    /// Whether the file of a record is one of these.
    fn find(&self, x: &Loaded) -> (r: Option<usize>)
        ensures r is Some ==> r.unwrap() < self.len(),
    {
        let n = self.used();
        let mut i = 0usize;
        while i < n
            invariant n == self.len(),
            decreases n - i,
        {
            let v = record(self, i)?;
            if same_file(v.device, v.inode, x.device, x.inode) { return Some(i); }
            i += 1;
        }
        None
    }

    /// Take a record in. It is given up if there is no room.
    fn add(&mut self, x: Fresh) -> (r: bool)
        requires x.valid(),
        ensures r ==> final(self).len() == old(self).len() + 1, !r ==> final(self).len() == old(self).len(),
    {
        let i = self.used();
        if i >= CHAIN {
            dispose(x);
            return false;
        }
        proof { use_type_invariant(&*self); }
        let record = x.record;
        let Tracked(duty) = x.duty;
        proof { self.duties.borrow_mut().tracked_insert(i as int, duty); }
        if !self.list.push(record) {
            let tracked duty = self.duties.borrow_mut().tracked_remove(i as int);
            dispose(Fresh { record, duty: Tracked(duty) });
            return false;
        }
        true
    }

    /// The number of the module, and the index of child `k`.
    fn note(&mut self, i: usize, module: Option<usize>, child: Option<(usize, u8)>) -> (r: bool)
        ensures final(self).len() == old(self).len(),
    {
        proof { use_type_invariant(&*self); }
        let Some(mut x) = self.list.item(i) else { return false; };
        if let Some(id) = module { x.module = id; }
        if let Some((k, id)) = child {
            if k >= 8 { return false; }
            x.children[k] = id;
        }
        self.list.set(i, x)
    }

    /// Give up everything.
    fn abandon(self) {
        proof { use_type_invariant(&self); }
        let list = self.list;
        let Tracked(mut duties) = self.duties;
        let mut i = list.len();
        while i > 0
            invariant
                i <= list.list().len(),
                forall|j: int| 0 <= j < i ==> (#[trigger] list.list()[j]).valid() && duties.dom().contains(j)
                    && duties[j].fits(list.list()[j]),
            decreases i,
        {
            i -= 1;
            if let Some(record) = list.item(i) {
                let tracked duty = duties.tracked_remove(i as int);
                dispose(Fresh { record, duty: Tracked(duty) });
            }
        }
        state::discard(list);
    }

    /// The first record; the others are given up.
    fn first(self) -> (r: Option<Fresh>)
        ensures r is Some ==> r.unwrap().valid(),
    {
        proof { use_type_invariant(&self); }
        let list = self.list;
        let Tracked(mut duties) = self.duties;
        let mut i = list.len();
        while i > 1
            invariant
                i <= list.list().len(), list.list().len() > 0 ==> i > 0,
                forall|j: int| 0 <= j < i ==> (#[trigger] list.list()[j]).valid() && duties.dom().contains(j)
                    && duties[j].fits(list.list()[j]),
            decreases i,
        {
            i -= 1;
            if let Some(record) = list.item(i) {
                let tracked duty = duties.tracked_remove(i as int);
                dispose(Fresh { record, duty: Tracked(duty) });
            }
        }
        let record = list.item(0);
        state::discard(list);
        let record = record?;
        let tracked duty = duties.tracked_remove(0);
        Some(Fresh { record, duty: Tracked(duty) })
    }

    /// Put all records into the table of the loader. Their images stay mapped
    /// from here on, so nobody has a duty any more.
    fn publish(self) {
        let n = self.used();
        let mut i = 0usize;
        while i < n
            decreases n - i,
        {
            match record(&self, i) {
                Some(v) => registry::append(v),
                None => state::give_up_process(),
            }
            i += 1;
        }
        proof { use_type_invariant(&self); }
        state::discard(self.list);
    }
}

/// Record `i` of a stage.
#[inline(never)]
fn record(stage: &Stage, i: usize) -> (r: Option<Loaded>)
    ensures r is Some <==> i < stage.len(), r is Some ==> r.unwrap().valid(),
{
    proof { use_type_invariant(stage); }
    stage.list.item(i)
}

pub(crate) fn open_local(path: &[u8], mode: i32) -> Option<usize>
    requires cstring(path@),
{
    let _guard = enter();
    if registry::exiting() { return None; }
    if let Some(p) = named(path, mode) { return Some(p); }
    if !explicit_path(path) { return None; }
    match acquire_path(path, mode, false)? {
        Opened::Existing(i) => Some(promote(i, mode)),
        Opened::Private(x) => stage_chain(x, mode),
    }
}

/// How the search for dependencies ended.
enum Grown {
    Failed,
    /// All are there; the last one depends on this published image, if any.
    Chain(usize),
    /// An image needs more than one other.
    Forest,
}

// An ordinary dlopen of a chain of images initializes immediately.
fn stage_chain(root: Fresh, mode: i32) -> Option<usize>
    requires root.valid(),
{
    let mut stage = Stage::new();
    if !stage.add(root) {
        stage.abandon();
        return None;
    }
    match grow_chain(&mut stage, mode) {
        Grown::Failed => {
            stage.abandon();
            None
        },
        Grown::Chain(old) => finish(stage, old, mode, false, None),
        // Reuse the root mapping but discard any transient private prefix.
        // No descriptor or initializer has been published at this point.
        Grown::Forest => runtime_forest(stage.first()?, mode),
    }
}

fn grow_chain(stage: &mut Stage, mode: i32) -> (r: Grown) {
    let mut left = CHAIN;
    while left > 0
        decreases left,
    {
        left -= 1;
        let n = stage.used();
        if n == 0 { return Grown::Failed; }
        let Some(last) = record(stage, n - 1) else { return Grown::Failed; };
        if last.image.local_dependency == 0 { return Grown::Chain(NO_DEPENDENCY); }
        if last.image.direct_count != 1 { return Grown::Forest; }
        if n == CHAIN { return Grown::Failed; }
        match sibling(last.image.string(last.image.local_dependency), last.name(), mode) {
            None => { return Grown::Failed; },
            Some(Opened::Existing(i)) => { return Grown::Chain(i); },
            Some(Opened::Private(child)) => {
                if stage.find(&child.record).is_some() {
                    dispose(child);
                    return Grown::Failed;
                }
                if !stage.add(child) { return Grown::Failed; }
            },
        }
    }
    Grown::Failed
}

/// The tables of a group for the search of symbols, in the order of the search.
/// Which images they are does not change before the group is given up.
type Group = Shelf<Module>;

spec fn sound(group: Group) -> bool {
    forall|j: int| 0 <= j < group.list().len() ==> #[trigger] group.list()[j].tables_valid()
}

#[inline(always)]
fn collect(group: &mut Group, m: Module) -> (r: bool)
    requires sound(*old(group)), m.tables_valid(),
    ensures sound(*final(group)), r ==> final(group).list().len() == old(group).list().len() + 1,
        r ==> final(group).list().last() == m,
        r ==> forall|j: int| 0 <= j < old(group).list().len() ==> #[trigger] final(group).list()[j] == old(group).list()[j],
{
    let r = group.push(m);
    proof {
        if r {
            assert forall|j: int| 0 <= j < group.list().len() implies #[trigger] group.list()[j].tables_valid() by {
                if j < old(group).list().len() { assert(group.list()[j] == old(group).list()[j]); }
            };
        }
    }
    r
}

/// Relocate and publish a staged chain or, at the start of the process, the
/// graph below the program, with the order in which it is initialized.
fn finish(stage: Stage, old: usize, mode: i32, startup: bool, order: Option<[usize; 8]>) -> Option<usize> {
    let mut stage = stage;
    let n = count();
    // SAFETY: tables are integers.
    let mut group = unsafe { Shelf::<Module>::fresh(MAX) };
    let done = link(&mut stage, &mut group, n, old, startup, order.is_some());
    state::discard(group);
    if !done {
        stage.abandon();
        return None;
    }
    let used = stage.used();
    if startup { announce(&stage); }
    if old != NO_DEPENDENCY { promote(old, mode); }
    stage.publish();
    if startup {
        // Keep an implicit reverse sequence only when it is exactly the
        // already validated schedule (the usual single linear chain).
        let plain = match &order {
            Some(a) => reversed(a, used),
            None => true,
        };
        registry::plan_startup(used, if plain { None } else { order });
    } else {
        let mut i = used;
        while i > 0
            invariant n <= MAX, i <= CHAIN,
            decreases i,
        {
            i -= 1;
            initialize(n + i);
        }
    }
    Some(handle_of(n))
}

fn reversed(a: &[usize; 8], used: usize) -> bool
    requires used <= 8,
{
    let mut j = 0usize;
    while j < used
        invariant used <= 8,
        decreases used - j,
    {
        match next_initializer(used, j) {
            Some(v) => if a[j] != v { return false; },
            None => { return false; },
        }
        j += 1;
    }
    true
}

/// No application callbacks or threads exist yet. All template pointer
/// relocations are final. Descriptor publication follows discovery order,
/// not the reverse order in which mapped providers were relocated.
fn announce(stage: &Stage) {
    let used = stage.used();
    let mut i = 0usize;
    while i < used
        decreases used - i,
    {
        let Some(x) = record(stage, i) else { state::give_up_process() };
        if x.module != 0 && (x.image.image.tls.memory == 0 || !state::install_tls(x.module, &x.image.image)) {
            // A descriptor published earlier points into this load.
            // Never unmap these images before terminating startup.
            state::give_up_process();
        }
        i += 1;
    }
}

/// Bind all images of a stage. `below` is a published image that the last
/// one needs. Nothing is published here except, for a single image, its
/// thread-local data as the last step.
fn link(stage: &mut Stage, group: &mut Group, n: usize, below: usize, startup: bool, scheduled: bool) -> (r: bool)
    requires sound(*old(group)), old(group).list().len() == 0,
{
    let used = stage.used();
    let mut i = 0usize;
    while i < used
        invariant used == stage.len(), used <= CHAIN, i <= used, sound(*group), group.list().len() == i,
        decreases used - i,
    {
        let Some(x) = record(stage, i) else { return false; };
        if !collect(group, x.image) { return false; }
        i += 1;
    }
    let mut prior = 0usize;
    if below != NO_DEPENDENCY {
        let Some((ids_below, m)) = scope(below) else { return false; };
        while prior < m && prior < 8
            invariant m <= 8, prior <= m, used <= CHAIN, sound(*group), group.list().len() == used + prior,
            decreases m - prior,
        {
            let Some(x) = get(ids_below[prior] as usize) else { return false; };
            if !collect(group, x.image) { return false; }
            prior += 1;
        }
    }
    if !chain_capacity(n, used, prior) { return false; }
    let total = used + prior;
    let whole = group.rest(0);
    proof { assert(group.list().skip(0) =~= group.list()); }
    let mut ids: Option<[usize; 8]> = None;
    let mut filter: Option<binding::StartupFilter> = None;
    if startup {
        if n != 0 || prior != 0 { return false; }
        let Some(given) = startup_modules(whole) else { return false; };
        i = 0;
        while i < used && i < 8
            invariant used <= CHAIN,
            decreases used - i,
        {
            if !stage.note(i, Some(given[i]), None) { return false; }
            i += 1;
        }
        ids = Some(given);
        filter = summary(whole);
    }
    i = used;
    while i > 0
        invariant
            i <= used <= CHAIN, total == group.list().len(), sound(*group), n + used <= MAX,
            whole@ == group.list(), filter is Some ==> filter.unwrap().among(whole),
            filter is Some ==> startup,
            forall|j: int| 0 <= j < whole.len() ==> #[trigger] whole[j].tables_valid(),
        decreases i,
    {
        i -= 1;
        if !scheduled {
            let Some(id) = edge_index(n, i, used, below) else { return false; };
            if id != NO_DEPENDENCY && (id >= MAX || !stage.note(i, None, Some((0, id as u8)))) { return false; }
        }
        let Some(x) = record(stage, i) else { return false; };
        let deps = if startup { whole } else { group.rest(i + 1) };
        let known = if startup { filter.as_ref() } else { None };
        let Some(module) = ready(&x, deps, startup || total == 1, ids.as_ref(), known) else { return false; };
        if !stage.note(i, Some(module), None) { return false; }
    }
    if startup {
        let Some(p) = active() else { return false; };
        if !relocs::relocate(&p.app, &p.library, whole, filter.as_ref()) { return false; }
    }
    true
}

/// Numbers for the thread-local data of a startup group, whose public names
/// may not be names of the C library.
fn startup_modules(group: &[Module]) -> (r: Option<[usize; 8]>)
    requires forall|j: int| 0 <= j < group.len() ==> #[trigger] group[j].tables_valid(),
{
    let p = active()?;
    let mut mask = [false; 8];
    let mut i = 0usize;
    if group.len() > 8 { return None; }
    while i < group.len()
        invariant group.len() <= 8, p.valid(), forall|j: int| 0 <= j < group.len() ==> #[trigger] group[j].tables_valid(),
        decreases group.len() - i,
    {
        let m = &group[i];
        if !binding::disjoint_definitions(m, &p.library) || !binding::startup_tls_profile(m) { return None; }
        mask[i] = m.image.tls.memory != 0;
        i += 1;
    }
    startup_ids(&mask, group.len(), state::next_tls())
}

/// At most one admitted dependency receives a short-lived summary: the one with
/// the most symbols. Failure here is never a new startup rejection.
#[allow(clippy::manual_range_contains)]
fn summary(group: &[Module]) -> (r: Option<binding::StartupFilter>)
    requires forall|j: int| 0 <= j < group.len() ==> #[trigger] group[j].tables_valid(),
    ensures r is Some ==> r.unwrap().among(group),
{
    let mut best = 0usize;
    let mut most = 0usize;
    let mut i = 0usize;
    while i < group.len()
        invariant most > 0 ==> best < group.len(),
        decreases group.len() - i,
    {
        let size = group[i].count;
        if 128 <= size && size <= 4096 && size >= most {
            best = i;
            most = size;
        }
        i += 1;
    }
    if most == 0 || best >= group.len() { return None; }
    binding::build_startup_filter(&group[best], best)
}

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

/// Iterative postorder, preserving the link editor's per-DSO DT_NEEDED order.
/// A graph with a cycle has none.
fn forest_order(edges: &[[usize; 8]; 8], roots: &[usize; 8], nr: usize, num: usize) -> (r: Option<[usize; 8]>)
    ensures r is Some ==> 0 < num <= 8 && (forall|j: int| 0 <= j < num ==> #[trigger] r.unwrap()[j] < num)
        && (forall|i: int, j: int| 0 <= i < j < num ==> #[trigger] r.unwrap()[i] != #[trigger] r.unwrap()[j])
        && (forall|i: int| 0 <= i < num ==> #[trigger] occurs(r.unwrap(), num as int, i))
        && (forall|j: int| 0 <= j < num ==> #[trigger] prior_edges(r.unwrap(), j, edges[r.unwrap()[j] as int])),
{
    if nr > 8 || num > 8 { return None; }
    let mut out = [NO_DEPENDENCY; 8];
    let mut nout = 0usize;
    let mut state = [0u8; 8];
    let mut path = [(0usize, 0usize); 8];
    // Every node is entered once, and leaves after at most eight edges.
    let mut steps = 128usize;
    let mut i = 0usize;
    while i < nr && i < 8
        invariant nr <= 8, num <= 8, nout <= 8,
        decreases nr - i,
    {
        let root = roots[i];
        i += 1;
        if root >= num { return None; }
        if state[root] == 2 { continue; }
        path[0] = (root, 0);
        state[root] = 1;
        let mut n = 1usize;
        while n != 0
            invariant n <= 8, num <= 8, nout <= 8,
            decreases steps,
        {
            if steps == 0 || n > 8 { return None; }
            steps -= 1;
            let (id, k) = path[n - 1];
            if id >= num { return None; }
            let ch = if k < 8 { edges[id][k] } else { NO_DEPENDENCY };
            if ch == NO_DEPENDENCY {
                state[id] = 2;
                if nout >= 8 { return None; }
                out[nout] = id;
                nout += 1;
                n -= 1;
            } else {
                path[n - 1] = (id, k + 1);
                if ch >= num { return None; }
                if state[ch] == 0 {
                    if n >= 8 { return None; }
                    path[n] = (ch, 0);
                    n += 1;
                    state[ch] = 1;
                } else if state[ch] != 2 {
                    return None;
                }
            }
        }
    }
    if nout == num && acceptable_order(&out, edges, num) { Some(out) } else { None }
}

/// Take a new image in, unless the group has it already. Its place.
fn add_owned(stage: &mut Stage, opened: Opened) -> (r: Option<usize>)
    requires opened.valid(),
    ensures r is Some ==> r.unwrap() < final(stage).len(), final(stage).len() >= old(stage).len(),
{
    match opened {
        Opened::Existing(_) => None,
        Opened::Private(x) => {
            if let Some(i) = stage.find(&x.record) {
                dispose(x);
                return Some(i);
            }
            let i = stage.used();
            if stage.add(x) { Some(i) } else { None }
        },
    }
}

// Select actual published versus staged indices without unchecked subtraction.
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

/// The images of a load in the order of the search for symbols, by the index
/// that they have or will have, and what the new ones need of each other.
struct Forest {
    queue: [u8; 8],
    end: usize,
    edges: [[usize; 8]; 8],
}

#[inline(never)]
fn runtime_forest(root: Fresh, mode: i32) -> Option<usize>
    requires root.valid(),
{
    let mut stage = Stage::new();
    if !stage.add(root) {
        stage.abandon();
        return None;
    }
    let base = count();
    let Some(schedule) = bind_forest(&mut stage, base, mode) else {
        stage.abandon();
        return None;
    };
    let num = stage.used();
    stage.publish();
    if mode_global(mode) { promote(base, mode); }
    // A constructor may reenter dlopen; all records are now fully relocated.
    let mut i = 0usize;
    while i < num && i < 8
        invariant num <= CHAIN,
        decreases num - i,
    {
        if let Some(id) = runtime_id(base, schedule[i]) { initialize(id); }
        i += 1;
    }
    Some(handle_of(base))
}

/// Find and relocate all images below the first one. The order in which they
/// are initialized.
fn bind_forest(stage: &mut Stage, base: usize, mode: i32) -> Option<[usize; 8]>
    requires base <= MAX,
{
    let found = grow_forest(stage, base, mode)?;
    let mut roots = [NO_DEPENDENCY; 8];
    roots[0] = 0;
    let num = stage.used();
    let schedule = forest_order(&found.edges, &roots, 1, num)?;
    // SAFETY: tables are integers.
    let mut group = unsafe { Shelf::<Module>::fresh(MAX) };
    let done = link_forest(stage, &mut group, base, &found, &schedule);
    state::discard(group);
    if done { Some(schedule) } else { None }
}

fn grow_forest(stage: &mut Stage, base: usize, mode: i32) -> (r: Option<Forest>)
    requires base <= MAX,
    ensures r is Some ==> r.unwrap().end <= 8,
{
    let (mut queue, mut end) = scope_append([u8::MAX; 8], 0, base)?;
    let mut edges = [[NO_DEPENDENCY; 8]; 8];
    let mut cursor = 0usize;
    while cursor < end && cursor < 8
        invariant cursor <= end <= 8, base <= MAX,
        decreases 8 - cursor,
    {
        let id = queue[cursor] as usize;
        if let Some(i) = staged_index(id, base, stage.used()) {
            let parent = record(stage, i)?;
            let mut row = [NO_DEPENDENCY; 8];
            let mut own = 0usize;
            let mut k = 0usize;
            while k < parent.image.direct_count && k < 8
                invariant
                    parent.valid(), own <= k <= parent.image.direct_count, cursor < end <= 8, base <= MAX,
                decreases parent.image.direct_count - k,
            {
                let child = match sibling(parent.image.string(parent.image.direct[k]), parent.name(), mode)? {
                    Opened::Existing(v) => v,
                    x => {
                        let local = add_owned(stage, x)?;
                        if own >= 8 { return None; }
                        row[own] = local;
                        own += 1;
                        runtime_id(base, local)?
                    },
                };
                let (next, len) = scope_append(queue, end, child)?;
                if !stage.note(i, None, Some((k, child as u8))) { return None; }
                queue = next;
                end = len;
                k += 1;
            }
            if i >= 8 { return None; }
            edges[i] = row;
        } else {
            let old = get(id)?;
            let (next, len) = scope_expand(queue, end, &old.children)?;
            queue = next;
            end = len;
        }
        cursor += 1;
    }
    Some(Forest { queue, end, edges })
}

/// The indices of all images that a new group may bind to: the global ones and
/// then its own.
fn searched(found: &Forest, base: usize) -> (r: Option<([u8; 32], usize)>)
    requires base <= MAX, found.end <= 8,
    ensures r is Some ==> r.unwrap().1 <= 32,
{
    let mut ids = [u8::MAX; 32];
    let mut len = 0usize;
    let mut i = 0usize;
    while i < base
        invariant base <= MAX, len <= 32,
        decreases base - i,
    {
        if get(i)?.global {
            let (next, n) = lookup_append(ids, len, i as u8)?;
            ids = next;
            len = n;
        }
        i += 1;
    }
    i = 0;
    while i < found.end && i < 8
        invariant found.end <= 8, len <= 32,
        decreases found.end - i,
    {
        let (next, n) = lookup_append(ids, len, found.queue[i])?;
        ids = next;
        len = n;
        i += 1;
    }
    Some((ids, len))
}

fn link_forest(stage: &mut Stage, group: &mut Group, base: usize, found: &Forest, schedule: &[usize; 8]) -> bool
    requires base <= MAX, found.end <= 8, sound(*old(group)),
{
    let Some(p) = active() else { return false; };
    let Some((ids, len)) = searched(found, base) else { return false; };
    let num = stage.used();
    let mut i = 0usize;
    while i < len && i < 32
        invariant len <= 32, sound(*group), p.valid(),
        decreases len - i,
    {
        let id = ids[i] as usize;
        let image = if let Some(k) = staged_index(id, base, num) {
            let Some(x) = record(stage, k) else { return false; };
            if x.image.image.tls.memory != 0 || !binding::disjoint_definitions(&x.image, &p.library) { return false; }
            x.image
        } else {
            let Some(x) = get(id) else { return false; };
            x.image
        };
        if !collect(group, image) { return false; }
        i += 1;
    }
    let all = group.rest(0);
    proof { assert(group.list().skip(0) =~= group.list()); }
    i = 0;
    while i < num && i < 8
        invariant num <= CHAIN, p.valid(), forall|j: int| 0 <= j < all.len() ==> #[trigger] all[j].tables_valid(),
        decreases num - i,
    {
        let Some(x) = record(stage, schedule[i]) else { return false; };
        // The true flag selects full group lookup in relocation; unlike startup
        // no executable relocation or TLS installation happens on this route.
        if !relocs::relocate_plugin(&x.image, &p.app, &p.library, all, 0, true, None, None) { return false; }
        i += 1;
    }
    true
}

/// The images below the program, whose file is `path`.
fn startup_forest(program: &Module, path: &[u8]) -> Option<usize>
    requires program.valid(), cstring(path@),
{
    let mut stage = Stage::new();
    let Some(schedule) = grow_startup(&mut stage, program, path) else {
        stage.abandon();
        return None;
    };
    finish(stage, NO_DEPENDENCY, STARTUP, true, Some(schedule))
}

/// RTLD_NOW | RTLD_GLOBAL.
const STARTUP: i32 = 0x102;

fn grow_startup(stage: &mut Stage, program: &Module, path: &[u8]) -> Option<[usize; 8]>
    requires program.valid(), cstring(path@),
{
    let nr = program.direct_count;
    if nr == 0 { return None; }
    let mut roots = [NO_DEPENDENCY; 8];
    let mut edges = [[NO_DEPENDENCY; 8]; 8];
    let mut i = 0usize;
    while i < nr && i < 8
        invariant program.valid(), cstring(path@), nr == program.direct_count,
        decreases nr - i,
    {
        let opened = sibling(program.string(program.direct[i]), path, STARTUP)?;
        roots[i] = add_owned(stage, opened)?;
        i += 1;
    }
    i = 0;
    while i < CHAIN
        decreases CHAIN - i,
    {
        if i >= stage.used() { break; }
        let parent = record(stage, i)?;
        let mut row = [NO_DEPENDENCY; 8];
        let mut k = 0usize;
        while k < parent.image.direct_count && k < 8
            invariant parent.valid(),
            decreases parent.image.direct_count - k,
        {
            let opened = sibling(parent.image.string(parent.image.direct[k]), parent.name(), STARTUP)?;
            let id = add_owned(stage, opened)?;
            row[k] = id;
            if !stage.note(i, None, Some((k, id as u8))) { return None; }
            k += 1;
        }
        edges[i] = row;
        i += 1;
    }
    let num = stage.used();
    forest_order(&edges, &roots, nr, num)
}

/// Load what the program needs besides the C library.
pub(crate) fn startup_chain(program: &Module) -> Option<usize>
    requires program.valid(),
{
    if program.direct_count == 0 || count() != 0 { return None; }
    let mut bytes = [0u8; 4096];
    let n = state::own_path(&mut bytes);
    if n <= 0 { return None; }
    // readlink leaves the terminating byte untouched in the zeroed array.
    let n = n as usize;
    if !kernel_link(&bytes, n) { return None; }
    // SAFETY: a zero byte is a byte.
    let mut path = unsafe { Shelf::<u8>::fresh(n + 1) };
    let r = if append(&mut path, &bytes, n + 1) {
        proof {
            assert(path.list() =~= bytes@.take(n + 1));
            assert(path.list().skip(0) =~= path.list());
        }
        startup_forest(program, path.rest(0))
    } else {
        None
    };
    state::discard(path);
    r
}

fn next_initializer(count:usize,completed:usize)->(r:Option<usize>)
    ensures r.is_some()==(0<count<=8 && completed<count),
        r.is_some() ==> r.unwrap()<count && r.unwrap() as int + completed as int + 1 == count
{if count<=8 && completed<count {Some(count-completed-1)}else{None}}

pub(crate) fn startup_constructors() {
    let (total, order) = registry::startup_plan();
    if total > 8 { state::give_up_process(); }
    let mut done = 0usize;
    while done < total && done < 8
        invariant total <= 8,
        decreases total - done,
    {
        let chosen = match order {
            Some(a) => Some(a[done]),
            None => next_initializer(total, done),
        };
        match chosen {
            Some(i) => { initialize(i); },
            None => state::give_up_process(),
        }
        done += 1;
    }
}

/// Call the destructors of the images that were initialized after the first
/// `stop`, the last one first.
pub(crate) fn shutdown(stop: usize) {
    let _guard = enter();
    registry::begin_exit();
    // There are at most as many as images, and no new one is loaded now.
    let mut left = MAX;
    while left > 0
        decreases left,
    {
        left -= 1;
        let which = registry::last_finished(stop);
        if which == 0 { return; }
        let mut i = 0usize;
        while let Some(v) = get(i)
            decreases MAX - i,
        {
            if v.sequence == which {
                let m = v.image;
                if !bootstrap::hooks(m.image.text, m.finalizers, m.fini_fn, true) { state::give_up_process(); }
                break;
            }
            i += 1;
        }
    }
}

/// The address of an exported name in one image, for the thread that asks if
/// the name is thread-local.
pub(crate) fn locate(m: &Module, module: usize, w: Span) -> usize
    requires m.tables_valid(), w.fixed(),
{
    let symbol = binding::exported_from(m, w);
    if symbol != 0 || module == 0 { return symbol; }
    match binding::tls_export(m, w) {
        Some((_, offset)) => state::tls_address(module, offset),
        None => 0,
    }
}

pub(crate) fn tls_base(module: usize) -> usize {
    if module == 0 { 0 } else { state::tls_address(module, 0) }
}

}

const _: () = {
    assert!(size_of::<Map>() == 40);
    assert!(core::mem::offset_of!(Loaded, map) == 0);
    assert!(core::mem::align_of::<Loaded>() <= 16);
};
