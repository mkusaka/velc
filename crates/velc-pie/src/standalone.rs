//! Self-relocation for native, statically linked Linux PIE.
//!
//! This is trusted *own executable input*, not a general ELF reader: while
//! forming the early image view we trust the GNU linker, the kernel's mapping
//! and the unchanged PHDR table. No environment, GOT, allocator, TLS or
//! process-local callbacks are available yet. The loader accepts one writable
//! PT_LOAD and symbol-free RELATIVE relocations only for a static executable.
//! When bootstrapping the owned interpreter, process only that RELATIVE
//! prefix. Checked loader code handles the remaining data GOT and seal.
#![no_std]
use vstd::prelude::*;

verus! {

const PAGE: usize = 4096;
#[cfg(target_arch = "x86_64")]
const RELATIVE: usize = 8;
#[cfg(target_arch = "aarch64")]
const RELATIVE: usize = 1027;
/// ELF machine of the only image this code may relocate: its own.
#[cfg(target_arch = "x86_64")]
const MACHINE: u16 = 62;
#[cfg(target_arch = "aarch64")]
const MACHINE: u16 = 183;

#[derive(Copy, Clone)]
struct Window {
    lo: usize,
    hi: usize,
}
impl Window {
    spec fn valid(self) -> bool { self.lo < self.hi }
    spec fn contains(self, v: Self) -> bool {
        self.lo <= v.lo && v.lo < v.hi && v.hi <= self.hi
    }

    #[inline(always)]
    fn from(start: usize, size: usize) -> (r: Option<Self>)
        ensures
            r.is_some() <==> size > 0 && start as int + size <= usize::MAX,
            r.is_some() ==> r.unwrap().valid() && r.unwrap().lo == start
                && r.unwrap().hi as int == start as int + size,
    {
        if size == 0 || size > usize::MAX - start { None }
        else { Some(Window{lo:start, hi:start + size}) }
    }

    #[inline(always)]
    fn covers(self, other: Self) -> (r: bool)
        ensures r == self.contains(other)
    {
        self.lo <= other.lo && other.lo < other.hi && other.hi <= self.hi
    }
}

#[repr(C)]
struct Header {
    ident: u64,
    ident_padding: usize,
    kind: u16,
    machine: u16,
    version: u32,
    entry: usize,
    phoff: usize,
    shoff: usize,
    flags: u32,
    ehsize: u16,
    phent: u16,
    phnum: u16,
    shent: u16,
    shnum: u16,
    stridx: u16,
}

#[repr(C)]
struct Phdr {
    kind: u32,
    flags: u32,
    offset: usize,
    vaddr: usize,
    paddr: usize,
    filesz: usize,
    memsz: usize,
    align: usize,
}

#[repr(C)]
struct Dynamic {
    tag: usize,
    value: usize,
}

#[repr(C)]
struct Rela {
    offset: usize,
    info: usize,
    addend: usize,
}

// Single-record, bounded reads. These consume the loaded image rather than
// an externally supplied file. The adapters require readable, stable mappings
// at the checked addresses; numerical bounds alone don't establish this.
#[verifier::external_body]
#[inline(always)]
unsafe fn header(at:usize) -> Header
    requires at > 0, at as int + 64 <= usize::MAX
{ unsafe { core::ptr::with_exposed_provenance::<Header>(at).read_unaligned() } }

#[verifier::external_body]
#[inline(always)]
unsafe fn program(at:usize) -> Phdr
    requires at > 0, at as int + 56 <= usize::MAX
{ unsafe { core::ptr::with_exposed_provenance::<Phdr>(at).read_unaligned() } }

#[verifier::external_body]
#[inline(always)]
unsafe fn dynamic(at:usize) -> Dynamic
    requires at > 0, at as int + 16 <= usize::MAX
{ unsafe { core::ptr::with_exposed_provenance::<Dynamic>(at).read_unaligned() } }

#[verifier::external_body]
#[inline(always)]
unsafe fn relocation(at:usize) -> Rela
    requires at > 0, at as int + 24 <= usize::MAX
{ unsafe { core::ptr::with_exposed_provenance::<Rela>(at).read_unaligned() } }

#[verifier::external_body]
#[inline(always)]
unsafe fn publish(base:usize, elf:&Image, data:&Rela, at:usize, value:usize)
    requires
        at > 0, at as int + 8 <= usize::MAX,
        elf.valid(base), data.info == RELATIVE, at as int == base as int + data.offset,
        elf.rw.lo <= at, at as int + 8 <= elf.rw.hi,
        at as int + 8 <= elf.tags.lo || at >= elf.tags.hi,
        base as int + data.addend <= usize::MAX ==> value as int == base as int + data.addend,
        base as int + data.addend > usize::MAX ==> value as int + usize::MAX as int + 1 == base as int + data.addend,
{
    let _=(base,elf,data);
    unsafe { core::ptr::with_exposed_provenance_mut::<usize>(at).write_unaligned(value) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn seal(locked:Window,address:usize, size:usize) -> bool
    requires
        address > 0, size > 0, address as int + size <= usize::MAX,
        address <= locked.lo, locked.lo < address as int + PAGE, locked.hi as int == address as int + size,
        address % PAGE == 0, size % PAGE == 0,
{
    let _=locked;
    let rc:usize;
    unsafe {
        #[cfg(target_arch = "x86_64")] core::arch::asm!(
            "syscall",
            inlateout("rax") 10usize => rc,
            in("rdi") address, in("rsi") size, in("rdx") 1usize,
            lateout("rcx") _, lateout("r11") _,
            options(nostack),
        ); #[cfg(target_arch = "aarch64")] { rc = crate::arch::syscall(crate::arch::Word::word(10usize), crate::arch::Word::word(address), crate::arch::Word::word(size), crate::arch::Word::word(1usize), 0, 0, 0) as _; }
    }
    rc == 0
}

#[inline(always)]
fn headers(base:usize,h:&Header) -> (r:Option<Window>)
    requires base > 0, base as int + 64 <= usize::MAX
    ensures r.is_some() ==> {
        let w=r.unwrap();
        &&& w.valid()
        &&& w.lo as int == base as int + 64
        &&& w.hi as int == base as int + 64 + h.phnum as int * 56
        &&& h.kind == 3 && h.machine == MACHINE && h.version == 1
        &&& h.phoff == 64 && h.ehsize == 64 && h.phent == 56 && h.phnum > 0
    }
{
    if h.ident & 0x00ff_ffff_ffff_ffff != 0x0001_0102_464c_457f
        || h.kind != 3 || h.machine != MACHINE || h.version != 1
        || h.phoff != 64 || h.ehsize != 64 || h.phent != 56 || h.phnum == 0 {
        return None;
    }
    Window::from(base+64,(h.phnum as usize)*56)
}

#[inline(always)]
fn map_at(base:usize,offset:usize,size:usize) -> (r:Option<Window>)
    ensures
        r.is_some() <==> size > 0 && base as int + offset + size <= usize::MAX,
        r.is_some() ==> r.unwrap().valid() && r.unwrap().lo as int == base as int + offset
            && r.unwrap().hi as int == base as int + offset + size
{
    if offset > usize::MAX-base { None }
    else { Window::from(base+offset,size) }
}

struct Image {
    ro: Window,
    rw: Window,
    tags: Window,
    locked: Window,
}

impl Image {
    spec fn valid(self, base:usize) -> bool {
        &&& self.ro.lo == base
        &&& self.ro.valid()
        &&& self.ro.hi <= self.rw.lo
        &&& self.rw.contains(self.tags)
        &&& self.rw.contains(self.locked)
        &&& self.locked.contains(self.tags)
        &&& self.locked.hi % PAGE == 0
        &&& (self.tags.hi - self.tags.lo) % 16 == 0
    }
}

#[inline(always)]
// Explicit failure branches retain the state in the verifier context.
#[allow(clippy::question_mark)]
unsafe fn image(base:usize, t:Window) -> (r:Option<Image>)
    requires base>=PAGE, t.valid(), t.lo as int == base as int + 64
    ensures r.is_some() ==> r.unwrap().valid(base)
{
    let mut at=t.lo;
    let mut ro=None;
    let mut rw=None;
    let mut tags=None;
    let mut locked=None;
    while at < t.hi
        invariant
            t.lo <= at <= t.hi,
            t.lo as int == base as int + 64, base >= PAGE
        decreases t.hi-at
    {
        if t.hi-at<56 { return None; }
        let p=unsafe {program(at)};
        if p.kind==1 {
            if p.filesz>p.memsz {return None;}
            if p.flags & 2 != 0 {
                if rw.is_some() || p.flags & 1 != 0 {return None;}
                rw=map_at(base,p.vaddr,p.memsz);
                if rw.is_none() {return None;}
            } else if p.vaddr==0 {
                if p.offset!=0 || ro.is_some() || p.flags!=4 {return None;}
                ro=map_at(base,p.vaddr,p.filesz);
                if ro.is_none() {return None;}
            }
        } else if p.kind==2 {
            if tags.is_some() || p.memsz!=p.filesz {return None;}
            tags=map_at(base,p.vaddr,p.filesz);
            if tags.is_none() {return None;}
        } else if p.kind==0x6474e552 {
            if locked.is_some() {return None;}
            locked=map_at(base,p.vaddr,p.memsz);
            if locked.is_none() {return None;}
        } else if p.kind==3 || (p.kind==0x6474e551 && p.flags&1!=0) {
            return None;
        }
        at+=56;
    }
    let Some(ro)=ro else {return None;};
    let Some(rw)=rw else {return None;};
    let Some(tags)=tags else {return None;};
    let Some(locked)=locked else {return None;};
    if ro.lo!=base || !ro.covers(t) || ro.hi>rw.lo
        || !rw.covers(tags) || !rw.covers(locked) || !locked.covers(tags)
        || locked.hi%PAGE!=0 || (tags.hi-tags.lo)%16!=0 {
        return None;
    }
    Some(Image{ro,rw,tags,locked})
}

// Only a self-contained, now-bound, non-IFUNC image is supported. No
// DT_NEEDED, JMPREL, REL, RELR, TEXTREL, or vector of external resolvers.
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn ordinary(tag:usize,value:usize,interpreter:bool) -> (r:bool)
    ensures
        r ==> tag!=1 && tag!=2 && tag!=17 && tag!=18 && tag!=19 && tag!=20
            && tag!=22 && tag!=23 && tag!=35 && tag!=36 && tag!=37,
        r && tag==30 ==> value==8,
        r ==> tag!=16,
        r && tag==0x6ffffffb ==> value==if interpreter {1usize} else {0x08000001usize},
{
    tag==4 || tag==5 || tag==6 || (10<=tag && tag<=13)
        || tag==21 || tag==24 || (25<=tag && tag<=28) || tag==32 || tag==33
        || tag==0x6ffffef5
        || (tag==30 && value==8)
        || (tag==0x6ffffffb && value==if interpreter {1usize} else {0x08000001usize})
}

#[inline(always)]
#[allow(clippy::question_mark)]
unsafe fn table(base:usize, elf:&Image, interpreter:bool) -> (r:Option<Window>)
    requires base>=PAGE, elf.valid(base)
    ensures r.is_some() ==> elf.ro.contains(r.unwrap())
            && (r.unwrap().hi-r.unwrap().lo)%24==0
{
    let mut at=elf.tags.lo;
    let mut rel=None;
    let mut size=None;
    let mut stride=false;
    let mut count=None;
    while at < elf.tags.hi
        invariant elf.valid(base), base>=PAGE, elf.tags.lo<=at<=elf.tags.hi
        decreases elf.tags.hi-at
    {
        if elf.tags.hi-at<16 {return None;}
        let d=unsafe {dynamic(at)};
        if d.tag==0 {
            let Some(rel)=rel else {return None;};
            let Some(size)=size else {return None;};
            let Some(entries)=map_at(base,rel,size) else {return None;};
            if !stride || !elf.ro.covers(entries) || size%24!=0 {return None;}
            if interpreter {
                // The GNU linker groups the relative prefix first. Validate
                // and apply only that prefix in the pre-GOT entry. The second
                // stage is responsible for every remaining data slot + seal.
                let Some(n)=count else {return None;};
                if n==0 || n>size/24 {return None;}
                let Some(prefix)=map_at(base,rel,n*24) else {return None;};
                if !elf.ro.covers(prefix) {return None;}
                return Some(prefix);
            }
            match count {Some(n) if n!=size/24 => return None, _ => {}}
            return Some(entries);
        } else if d.tag==7 && rel.is_none() {
            rel=Some(d.value);
        } else if d.tag==8 && size.is_none() {
            size=Some(d.value);
        } else if d.tag==9 && d.value==24 && !stride {
            stride=true;
        } else if d.tag==0x6ffffff9 && count.is_none() {
            count=Some(d.value);
        } else if !ordinary(d.tag,d.value,interpreter) {
            return None;
        }
        at+=16;
    }
    None
}

#[inline(always)]
#[allow(clippy::question_mark)]
fn destination(base:usize, elf:&Image, data:&Rela) -> (r:Option<Window>)
    ensures r.is_some() ==> {
        let d=r.unwrap();
        &&& d.lo as int == base as int + data.offset
        &&& d.hi as int == d.lo as int + 8
        &&& data.info==RELATIVE
        &&& elf.rw.contains(d)
        &&& d.hi<=elf.tags.lo || d.lo>=elf.tags.hi
    }
{
    let Some(d)=map_at(base,data.offset,8) else {return None;};
    if data.info!=RELATIVE || !elf.rw.covers(d)
        || d.hi>elf.tags.lo && d.lo<elf.tags.hi {
        return None;
    }
    Some(d)
}

// The ELF AMD64 relocation value is B + A in a 64-bit word. This is
// modular arithmetic: a signed RELA addend need not be a valid pointer.
#[inline(always)]
fn relocate_value(base:usize, entry:usize) -> (r:usize)
    ensures
        base as int + entry <= usize::MAX ==> r as int == base as int + entry,
        base as int + entry > usize::MAX ==> r as int + usize::MAX as int + 1 == base as int + entry,
{ base.wrapping_add(entry) }

#[inline(always)]
unsafe fn apply(base:usize, elf:&Image, t:Window) -> (r:bool)
    requires base>=PAGE, elf.valid(base), elf.ro.contains(t)
    ensures r ==> (t.hi-t.lo)%24 == 0
{
    let mut at=t.lo;
    while at < t.hi
        invariant
            elf.valid(base), base>=PAGE, elf.ro.contains(t),
            t.lo<=at<=t.hi, (at-t.lo)%24==0,
        decreases t.hi-at
    {
        if t.hi-at<24 {return false;}
        let data=unsafe {relocation(at)};
        let Some(d)=destination(base,elf,&data) else {return false;};
        let result=relocate_value(base,data.addend);
        assert(t.hi<=d.lo);
        unsafe {publish(base,elf,&data,d.lo,result)};
        at+=24;
    }
    true
}

#[inline(always)]
fn relro(locked:Window) -> (w:Window)
    requires locked.valid(), locked.lo >= PAGE, locked.hi % PAGE==0
    ensures
        w.contains(locked), w.lo>0, w.lo%PAGE==0, (w.hi-w.lo)%(PAGE as int)==0,
        w.hi==locked.hi, w.lo as int + PAGE > locked.lo,
{
    Window{lo:locked.lo-locked.lo%PAGE,hi:locked.hi}
}

#[inline(always)]
#[allow(clippy::manual_is_multiple_of)]
unsafe fn bootstrap(base:usize,interpreter:bool) -> bool {
    if base<PAGE || base%PAGE!=0 || base>usize::MAX-64 {return false;}
    let h=unsafe {header(base)};
    let Some(t)=headers(base,&h) else {return false;};
    let Some(elf)=(unsafe {image(base,t)}) else {return false;};
    let Some(entries)=(unsafe {table(base,&elf,interpreter)}) else {return false;};
    if !unsafe {apply(base,&elf,entries)} {return false;}
    if interpreter {return true;}
    let w=relro(elf.locked);
    unsafe {seal(elf.locked,w.lo,w.hi-w.lo)}
}
}

const _: () = {
    assert!(core::mem::size_of::<usize>() == 8);
    assert!(core::mem::size_of::<Header>() == 64);
    assert!(core::mem::size_of::<Phdr>() == 56);
    assert!(core::mem::size_of::<Dynamic>() == 16);
    assert!(core::mem::size_of::<Rela>() == 24);
};
core::arch::global_asm!(".hidden __velc_relocate");

/// # Safety
/// Called once from the static PIE entry with the address of its mapped,
/// linker-owned ELF header. Nothing may access relocated data concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_relocate(base: usize) -> bool {
    unsafe { bootstrap(base, false) }
}

core::arch::global_asm!(".hidden __velc_relocate_interp");
/// # Safety
/// The linker-owned interpreter is the current process' trusted, kernel-mapped
/// native ET_DYN with no dependencies. Called once before reading the GOT.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_relocate_interp(base: usize) -> bool {
    unsafe { bootstrap(base, true) }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
