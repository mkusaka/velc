//! Self-relocation for native, statically linked Linux PIE.
//!
//! This is trusted *own executable input*, not a general ELF reader: while
//! forming the early image view we trust the GNU linker, the kernel's mapping
//! and the unchanged PHDR table. No environment, GOT, allocator, TLS or
//! process-local callbacks are available yet. The loader accepts one writable
//! PT_LOAD and symbol-free relative relocations only for a static executable.
//! On AArch64 it accepts what a linker makes without special options, as musl
//! does: headers in the text segment, no RELRO, lazy flags, RELR.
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

/// Accept every ordinary static PIE instead of one linker profile.
#[cfg(target_arch = "x86_64")]
const ANY_PROFILE: bool = false;
#[cfg(target_arch = "aarch64")]
const ANY_PROFILE: bool = true;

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
unsafe fn packed(at:usize) -> usize
    requires at > 0, at as int + 8 <= usize::MAX
{ unsafe { core::ptr::with_exposed_provenance::<usize>(at).read_unaligned() } }

/// Add the load bias to one slot named by a RELR table.
#[verifier::external_body]
#[inline(always)]
unsafe fn adjust(base:usize, elf:&Image, at:usize)
    requires
        elf.valid(base), elf.holds(at, 8),
        at as int + 8 <= elf.tags.lo || at >= elf.tags.hi,
{
    let _=elf;
    let slot=core::ptr::with_exposed_provenance_mut::<usize>(at);
    unsafe { slot.write_unaligned(slot.read_unaligned().wrapping_add(base)) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn publish(base:usize, elf:&Image, data:&Rela, at:usize, value:usize)
    requires
        at > 0, at as int + 8 <= usize::MAX,
        elf.valid(base), data.info == RELATIVE, at as int == base as int + data.offset,
        elf.holds(at, 8),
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
    /// The rest of the data, where the linker gave what is sealed later a
    /// segment of its own.
    more: Option<Window>,
    tags: Window,
    locked: Option<Window>,
}

impl Image {
    spec fn valid(self, base:usize) -> bool {
        &&& self.ro.lo == base
        &&& self.ro.valid()
        &&& self.ro.hi <= self.rw.lo
        &&& self.rw.contains(self.tags)
        &&& self.more.is_some() ==> ANY_PROFILE && self.more.unwrap().valid() && self.rw.hi <= self.more.unwrap().lo
        &&& self.locked.is_some() || ANY_PROFILE
        &&& self.locked.is_some() ==> {
            let locked=self.locked.unwrap();
            &&& self.rw.contains(locked)
            &&& locked.contains(self.tags)
            &&& locked.hi % PAGE == 0
        }
        &&& (self.tags.hi - self.tags.lo) % 16 == 0
    }
    /// These bytes are in one of the writable segments.
    spec fn holds(self, at:usize, n:int) -> bool {
        ||| self.rw.lo <= at && at as int + n <= self.rw.hi
        ||| self.more.is_some() && self.more.unwrap().lo <= at && at as int + n <= self.more.unwrap().hi
    }
    #[inline(always)]
    fn writable(&self, w:Window) -> (r:bool)
        ensures r ==> w.valid() && self.holds(w.lo, w.hi-w.lo)
    {
        self.rw.covers(w) || match self.more {
            Some(more) => more.covers(w),
            None => false,
        }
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
    let mut rw:Option<Window>=None;
    let mut more=None;
    let mut tags=None;
    let mut locked=None;
    while at < t.hi
        invariant
            t.lo <= at <= t.hi,
            t.lo as int == base as int + 64, base >= PAGE,
            rw.is_some() ==> rw.unwrap().valid(),
            more.is_some() ==> ANY_PROFILE && more.unwrap().valid() && rw.is_some() && rw.unwrap().hi <= more.unwrap().lo,
        decreases t.hi-at
    {
        if t.hi-at<56 { return None; }
        let p=unsafe {program(at)};
        if p.kind==1 {
            if p.filesz>p.memsz {return None;}
            if p.flags & 2 != 0 {
                if p.flags & 1 != 0 {return None;}
                let Some(w)=map_at(base,p.vaddr,p.memsz) else {return None;};
                match rw {
                    None => {rw=Some(w);},
                    Some(first) => {
                        if !ANY_PROFILE || more.is_some() || w.lo<first.hi {return None;}
                        more=Some(w);
                    },
                }
            } else if p.vaddr==0 {
                if p.offset!=0 || ro.is_some()
                    || !(p.flags==4 || ANY_PROFILE && p.flags==5) {return None;}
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
        } else if p.kind==3 || (!ANY_PROFILE && p.kind==0x6474e551 && p.flags&1!=0) {
            return None;
        }
        at+=56;
    }
    let Some(ro)=ro else {return None;};
    let Some(rw)=rw else {return None;};
    let Some(tags)=tags else {return None;};
    if ro.lo!=base || !ro.covers(t) || ro.hi>rw.lo
        || !rw.covers(tags) || (tags.hi-tags.lo)%16!=0 {
        return None;
    }
    let locked=match locked {
        Some(l) if rw.covers(l) && l.covers(tags) && l.hi%PAGE==0 => Some(l),
        // Nothing to seal, or nothing that whole pages can seal.
        _ if ANY_PROFILE => None,
        _ => return None,
    };
    Some(Image{ro,rw,more,tags,locked})
}

// Only a self-contained, non-IFUNC image is supported. No DT_NEEDED, JMPREL,
// REL, TEXTREL, or vector of external resolvers. One profile is also bound now
// and has no RELR.
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn ordinary(tag:usize,value:usize,interpreter:bool) -> (r:bool)
    ensures
        r ==> tag!=1 && tag!=2 && tag!=17 && tag!=18 && tag!=19 && tag!=20
            && tag!=22 && tag!=23 && tag!=35 && tag!=36 && tag!=37,
        r && tag==30 ==> ANY_PROFILE || value==8,
        r ==> ANY_PROFILE || tag!=16,
        r && tag==0x6ffffffb ==> ANY_PROFILE || value==if interpreter {1usize} else {0x08000001usize},
{
    // Flags 4 is TEXTREL. The processor tags only describe BTI, PAC and
    // variant calls in a PLT.
    ANY_PROFILE && (tag==16 || tag==0x6ffffffb || (tag==30 && value&4==0)
        || tag==0x70000001 || tag==0x70000003 || tag==0x70000005) ||
    tag==4 || tag==5 || tag==6 || (10<=tag && tag<=13)
        || tag==21 || tag==24 || (25<=tag && tag<=28) || tag==32 || tag==33
        || tag==0x6ffffef5
        || (tag==30 && value==8)
        || (tag==0x6ffffffb && value==if interpreter {1usize} else {0x08000001usize})
}

struct Tables {
    rela: Option<Window>,
    relr: Option<Window>,
}

impl Tables {
    spec fn valid(self, elf:Image) -> bool {
        &&& self.rela.is_some() ==> elf.ro.contains(self.rela.unwrap())
            && (self.rela.unwrap().hi-self.rela.unwrap().lo)%24==0
        &&& self.relr.is_some() ==> elf.ro.contains(self.relr.unwrap())
            && (self.relr.unwrap().hi-self.relr.unwrap().lo)%8==0
        &&& self.rela.is_some() && self.relr.is_none() || ANY_PROFILE
    }
}

#[inline(always)]
#[allow(clippy::question_mark)]
unsafe fn table(base:usize, elf:&Image, interpreter:bool) -> (r:Option<Tables>)
    requires base>=PAGE, elf.valid(base)
    ensures r.is_some() ==> r.unwrap().valid(*elf)
{
    let mut words=None;
    let mut extent=None;
    let mut at=elf.tags.lo;
    let mut rel=None;
    let mut size=None;
    let mut stride=false;
    let mut count=None;
    while at < elf.tags.hi
        invariant elf.valid(base), base>=PAGE, elf.tags.lo<=at<=elf.tags.hi,
            !ANY_PROFILE ==> words.is_none() && extent.is_none()
        decreases elf.tags.hi-at
    {
        if elf.tags.hi-at<16 {return None;}
        let d=unsafe {dynamic(at)};
        if d.tag==0 {
            let relr=match (words,extent) {
                (None,None) => None,
                (Some(from),Some(bytes)) => {
                    let Some(w)=map_at(base,from,bytes) else {return None;};
                    if !elf.ro.covers(w) || bytes%8!=0 {return None;}
                    Some(w)
                },
                _ => return None,
            };
            if ANY_PROFILE && !interpreter {
                let none=match size {None => rel.is_none(), Some(n) => n==0};
                if none {return Some(Tables{rela:None,relr});}
            }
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
                if relr.is_some() {return None;}
                return Some(Tables{rela:Some(prefix),relr:None});
            }
            match count {Some(n) if n!=size/24 => return None, _ => {}}
            return Some(Tables{rela:Some(entries),relr});
        } else if ANY_PROFILE && d.tag==36 && words.is_none() {
            words=Some(d.value);
        } else if ANY_PROFILE && d.tag==35 && extent.is_none() {
            extent=Some(d.value);
        } else if ANY_PROFILE && d.tag==37 && d.value==8 {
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
        &&& d.valid() && elf.holds(d.lo, 8)
        &&& d.hi<=elf.tags.lo || d.lo>=elf.tags.hi
    }
{
    let Some(d)=map_at(base,data.offset,8) else {return None;};
    if data.info!=RELATIVE || !elf.writable(d)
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

/// One relative word that is writable data outside the dynamic table.
#[inline(always)]
unsafe fn shift(base:usize, elf:&Image, at:usize) -> (r:bool)
    requires elf.valid(base)
{
    let Some(d)=Window::from(at,8) else {return false;};
    if !elf.writable(d) || d.hi>elf.tags.lo && d.lo<elf.tags.hi {return false;}
    unsafe {adjust(base,elf,at)};
    true
}

/// RELR: an even word is the offset of a slot, an odd word is a bitmap of
/// the 63 slots after the ones already covered.
#[inline(always)]
#[allow(clippy::manual_is_multiple_of)]
unsafe fn apply_packed(base:usize, elf:&Image, t:Window) -> (r:bool)
    requires base>=PAGE, elf.valid(base), elf.ro.contains(t), (t.hi-t.lo)%8==0
{
    let mut at=t.lo;
    let mut next=0usize;
    while at < t.hi
        invariant elf.valid(base), base>=PAGE, elf.ro.contains(t),
            t.lo<=at<=t.hi, (t.hi-t.lo)%8==0, (at-t.lo)%8==0,
        decreases t.hi-at
    {
        let word=unsafe {packed(at)};
        if word%2==0 {
            let Some(d)=map_at(base,word,8) else {return false;};
            if !unsafe {shift(base,elf,d.lo)} {return false;}
            next=d.hi;
        } else {
            if next==0 || next>usize::MAX-504 {return false;}
            let mut bits=word/2;
            let mut i=0usize;
            while bits!=0 && i<63
                invariant elf.valid(base), i<=63, next as int+504<=usize::MAX
                decreases 63-i
            {
                if bits%2!=0 && !unsafe {shift(base,elf,next+i*8)} {return false;}
                bits/=2;
                i+=1;
            }
            next+=504;
        }
        at+=8;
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
    let Some(tables)=(unsafe {table(base,&elf,interpreter)}) else {return false;};
    #[allow(clippy::collapsible_if)] // Verus has no let chains.
    if let Some(entries)=tables.rela {
        if !unsafe {apply(base,&elf,entries)} {return false;}
    }
    #[allow(clippy::collapsible_if)] // Verus has no let chains.
    if let Some(entries)=tables.relr {
        if !unsafe {apply_packed(base,&elf,entries)} {return false;}
    }
    if interpreter {return true;}
    let Some(locked)=elf.locked else {return true;};
    let w=relro(locked);
    // A kernel with larger pages can refuse this protection.
    let sealed=unsafe {seal(locked,w.lo,w.hi-w.lo)};
    sealed || ANY_PROFILE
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
