//! Linux x86-64 two-image program loader. The kernel's mapped files and
//! the GNU ld profile are trusted. Numeric checks do not make this a parser
//! for untrusted ELF input. There is no search path, file opening or dlopen.
use vstd::prelude::*;
verus! {
pub const PAGE: usize = 4096;
#[cfg(target_arch = "x86_64")]
pub const MACHINE: u16 = 62;
#[cfg(target_arch = "aarch64")]
pub const MACHINE: u16 = 183;
#[derive(Copy,Clone)]
pub struct Span { pub lo:usize, pub hi:usize }

impl Span {
    pub open spec fn valid(self) -> bool { 0<self.lo<self.hi }
    pub open spec fn inside(self,inner:Self) -> bool {
        self.valid() && self.lo<=inner.lo<inner.hi<=self.hi
    }
    pub open spec fn permits(self, p:usize, n:usize) -> bool {
        0<self.lo<=p && 0<n && p as int + n <= self.hi
    }

    #[inline(always)]
    pub fn empty() -> (r:Self)
        ensures r.lo==0, r.hi==0
    { Self{lo:0,hi:0} }

    #[inline(always)]
    pub fn has(self, p:usize,n:usize)->(r:bool)
        ensures r==self.permits(p,n)
    { self.lo>0 && p>=self.lo && n>0 && self.hi>=p && n<=self.hi-p }

    #[inline(always)]
    pub fn contains(self,other:Self)->(r:bool)
        ensures r==self.inside(other)
    { self.lo>0 && self.lo<=other.lo && other.lo<other.hi && other.hi<=self.hi }

    #[inline(always)]
    pub fn at(base:usize,off:usize,n:usize) -> (r:Self)
        ensures
            r.valid() <==> base>0 && n>0 && base as int+off+n<=usize::MAX,
            r.valid() ==> r.lo as int == base as int+off && r.hi as int == base as int+off+n,
            !r.valid() ==> r.lo==0 && r.hi==0
    {
        if base==0 || n==0 || off>usize::MAX-base || n>usize::MAX-(base+off) {return Self::empty();}
        Self{lo:base+off,hi:base+off+n}
    }
}

#[repr(C)]
pub struct Header {
    pub ident: u64, pub ident2: u64, pub kind:u16, pub machine:u16, pub version:u32, pub entry:usize,
    pub phoff:usize, pub shoff:usize, pub flags:u32, pub ehsize:u16, pub phentsize:u16, pub phnum:u16,
    pub shentsize:u16, pub shnum:u16, pub shstrndx:u16,
}

#[repr(C)]
pub struct Program {
    pub typ:u32, pub flags:u32, pub offset:usize, pub vaddr:usize, pub paddr:usize, pub filesz:usize, pub memsz:usize, pub align:usize,
}
#[repr(C)]
pub struct Dyn {pub tag:usize, pub val:usize}
#[repr(C)]
pub struct Sym { pub name:u32, pub info:u8, pub other:u8, pub ndx:u16, pub value:usize, pub size:usize }
#[repr(C)]
pub struct Rela {pub offset:usize,pub info:usize,pub addend:usize}

// The only implicit source of ELF addresses before these checks is the
// kernel-selected image header and program-header table. All further
// accesses must fall inside a range and are made with unaligned reads.
#[verifier::external_body]
pub unsafe fn ehdr(base:usize)->Header
    requires base>=PAGE,base as int+64<=usize::MAX
{ unsafe {core::ptr::with_exposed_provenance::<Header>(base).read_unaligned()} }
#[verifier::external_body]
pub unsafe fn phdr(_block:Span,p:usize)->Program
    requires _block.permits(p,56)
{ unsafe {core::ptr::with_exposed_provenance::<Program>(p).read_unaligned()} }
#[verifier::external_body]
pub unsafe fn dynamic(_block:Span,p:usize)->Dyn
    requires _block.permits(p,16)
{ unsafe {core::ptr::with_exposed_provenance::<Dyn>(p).read_unaligned()} }
// ELF64_Sym is decoded from the admitted read-only byte view. Keeping
// the equality on the actual reader allows independently repeated scans
// of the same slot to reason about the same name and binding metadata.
pub open spec fn elf_word16(p:usize)->u16 {
    frozen(p) as u16 | ((frozen((p+1) as usize) as u16)<<8u16)
}

pub open spec fn elf_word32(p:usize)->u32 {
    elf_word16(p) as u32 | ((elf_word16((p+2) as usize) as u32)<<16u32)
}

pub open spec fn elf_word64(p:usize)->u64 {
    elf_word32(p) as u64 | ((elf_word32((p+4) as usize) as u64)<<32u64)
}

pub open spec fn elf_symbol(p:usize)->Sym {
    Sym{
        name:elf_word32(p),info:frozen((p+4) as usize),other:frozen((p+5) as usize),
        ndx:elf_word16((p+6) as usize),value:elf_word64((p+8) as usize) as usize,
        size:elf_word64((p+16) as usize) as usize,
    }
}

#[inline(always)]
unsafe fn symbol_word16(block:Span,p:usize)->(v:u16)
    requires block.permits(p,2)
    ensures v==elf_word16(p)
{
    let lo=unsafe {octet(block,p)};
    let hi=unsafe {octet(block,p+1)};
    lo as u16 | ((hi as u16)<<8u16)
}

#[inline(always)]
unsafe fn symbol_word32(block:Span,p:usize)->(v:u32)
    requires block.permits(p,4)
    ensures v==elf_word32(p)
{
    let lo=unsafe {symbol_word16(block,p)};
    let hi=unsafe {symbol_word16(block,p+2)};
    lo as u32 | ((hi as u32)<<16u32)
}

#[inline(always)]
unsafe fn symbol_word64(block:Span,p:usize)->(v:u64)
    requires block.permits(p,8)
    ensures v==elf_word64(p)
{
    let lo=unsafe {symbol_word32(block,p)};
    let hi=unsafe {symbol_word32(block,p+4)};
    lo as u64 | ((hi as u64)<<32u64)
}

#[inline(always)]
pub unsafe fn symbol(block:Span,p:usize)->(s:Sym)
    requires block.permits(p,24)
    ensures s==elf_symbol(p)
{
    unsafe {Sym{
        name:symbol_word32(block,p),info:octet(block,p+4),other:octet(block,p+5),
        ndx:symbol_word16(block,p+6),value:symbol_word64(block,p+8) as usize,
        size:symbol_word64(block,p+16) as usize,
    }}
}
/// The checked relocation policy names operations by their x86_64 numbers.
/// AArch64 records are translated once, where they are read; the symbol index
/// is kept and an unlisted operation becomes one that every route rejects.
#[cfg(target_arch = "aarch64")]
pub fn logical_kind(info:usize)->(r:usize)
    ensures
        r as u64 / 4294967296u64 == info as u64 / 4294967296u64,
        ({
            let kind=info as u64 % 4294967296u64;
            r as u64 % 4294967296u64==if kind==257 {1u64} else if kind==1024 {5u64}
                else if kind==1025 {6u64} else if kind==1026 {7u64} else if kind==1027 {8u64}
                else if kind==1028 {16u64} else if kind==1029 {17u64} else if kind==1030 {18u64}
                else if kind==1031 {36u64} else {4294967295u64}
        }),
{
    let whole=info as u64;
    let kind=whole%4294967296u64;
    let logical=match kind {
        257=>1u64,1024=>5,1025=>6,1026=>7,1027=>8,1028=>16,1029=>17,1030=>18,1031=>36,
        _=>4294967295u64,
    };
    (whole-kind+logical) as usize
}
#[verifier::external_body]
pub unsafe fn rela(_block:Span,p:usize)->Rela
    requires _block.permits(p,24)
{
    #[allow(unused_mut)]
    let mut row=unsafe {core::ptr::with_exposed_provenance::<Rela>(p).read_unaligned()};
    #[cfg(target_arch = "aarch64")]
    {row.info=logical_kind(row.info);}
    row
}
#[verifier::external_body]
pub unsafe fn number(_block:Span,p:usize)->u32
    requires _block.permits(p,4)
{ unsafe {core::ptr::with_exposed_provenance::<u32>(p).read_unaligned()} }
// Dynamic strings are immutable for the binding phase. Only their physical
// byte association is trusted; cursor, equality, and termination are checked.
pub uninterp spec fn frozen(p:usize)->u8;
#[verifier::external_body]
pub unsafe fn octet(_block:Span,p:usize)->(r:u8)
    requires _block.permits(p,1)
    ensures r==frozen(p)
{ unsafe {core::ptr::with_exposed_provenance::<u8>(p).read()} }
#[verifier::external_body]
pub unsafe fn address(_block:Span,p:usize)->usize
    requires _block.permits(p,8)
{ unsafe {core::ptr::with_exposed_provenance::<usize>(p).read_unaligned()} }

#[derive(Copy,Clone)]
pub struct Template {pub start:usize,pub files:usize,pub memory:usize,pub align:usize}
impl Template {
    pub open spec fn admissible(self,locked:Span)->bool {
        &&& self.start>0 && self.files<=self.memory && 0<self.memory<=536870912
        &&& self.files==0 || locked.permits(self.start,self.files)
        &&& 1<=self.align<=2097152
        &&& self.align & ((self.align-1) as usize)==0
    }
    #[inline(always)]
    pub fn validate(self,locked:Span)->(r:bool)
        ensures r==self.admissible(locked)
    {
        self.start!=0 && self.files<=self.memory && self.memory>0 && self.memory<=536870912 &&
         (self.files==0 || locked.has(self.start,self.files)) && self.align>0 && self.align<=2097152 &&
         (self.align&(self.align-1))==0
    }
}

// Logical bytes and kernel page protection are different. GNU ld may end
// the last writable PT_LOAD just before an aligned PT_GNU_RELRO end.
#[allow(clippy::manual_is_multiple_of)]
pub fn relro_bytes(data:Span,requested:Span,app:bool,plugin:bool)->(r:Option<Span>)
    ensures r.is_some() <==> (
        data.lo!=0 && data.lo<=requested.lo && requested.lo<requested.hi &&
        requested.hi%PAGE==0 && requested.lo<data.hi &&
        (requested.hi<=data.hi || ((app||plugin) && (requested.hi as int)-(data.hi as int) < PAGE &&
        (requested.hi as int-1)/(PAGE as int)==(data.hi as int-1)/(PAGE as int)))),
      match r {
      Some(x)=>data.inside(x) && requested.inside(x) && x.lo==requested.lo &&
        requested.hi%PAGE==0 &&
        (if requested.hi!=x.hi {(app||plugin) && x.hi==data.hi &&
           requested.hi as int-(data.hi as int)<PAGE &&
           (requested.hi-1)/(PAGE as int)==(data.hi-1)/(PAGE as int)} else {true}),
      None=>true,
    },
{
    if data.lo==0 || requested.lo<data.lo || requested.hi<=requested.lo ||
       requested.hi%PAGE!=0 || data.hi<=requested.lo {return None;}
    if requested.hi<=data.hi {return Some(requested);}
    if !(app||plugin) || requested.hi-data.hi>=PAGE ||
       (requested.hi-1)/PAGE!=(data.hi-1)/PAGE {return None;}
    Some(Span{lo:requested.lo,hi:data.hi})
}

#[derive(Copy,Clone)]
pub struct Image {
    pub tls:Template,
    pub base:usize, pub phdr:Span, pub count:usize, pub entry:usize,
    pub ro:Span, pub text:Span, pub constants:Span,
    pub data:Span, pub dynamic:Span, pub locked:Span, pub protection:Span, pub interp:Span,
}
impl Image {
    pub open spec fn valid(self) -> bool {
        &&& self.tls.memory==0 || self.tls.admissible(self.locked)
        &&& self.base>=PAGE
        &&& self.ro.lo==self.base
        &&& self.ro.inside(self.phdr)
        &&& self.phdr.lo as int==self.base as int+64
        &&& 0<self.count<=65535
        &&& self.phdr.hi as int==self.phdr.lo as int+self.count as int*56
        &&& self.text.valid()
        &&& self.entry==0 || self.text.permits(self.entry,1)
        &&& self.ro.hi<=self.text.lo
        &&& self.text.hi<=self.data.lo
        &&& self.data.inside(self.locked)
        &&& self.protection.inside(self.locked)
        &&& self.protection.lo==self.locked.lo && self.protection.hi%PAGE==0
        &&& self.protection.hi==self.locked.hi || (self.locked.hi==self.data.hi &&
             self.protection.hi as int-(self.data.hi as int)<PAGE &&
             (self.protection.hi-1)/(PAGE as int)==(self.data.hi-1)/(PAGE as int))
        &&& self.locked.inside(self.dynamic)
        &&& (self.dynamic.hi-self.dynamic.lo)%16==0
    }
    #[inline(always)]
    pub fn owns(self,p:usize,n:usize)->(r:bool)
        ensures r==(self.ro.permits(p,n)||self.text.permits(p,n)||
                    self.constants.permits(p,n)||self.data.permits(p,n))
    {
        self.ro.has(p,n)||self.text.has(p,n)||self.constants.has(p,n)||self.data.has(p,n)
    }
}

// Kernel's AT_PHDR and the linker's __ehdr_start identify distinct images.
// Exactly one R header, R-X code and RW data load; one optional R const.
#[allow(clippy::manual_is_multiple_of)]
pub unsafe fn describe(base:usize,app:bool,plugin:bool)->(r:Option<Image>)
    ensures
        r.is_some() ==> r.unwrap().valid() && r.unwrap().base==base,
        r.is_some() ==> (r.unwrap().entry==0)==plugin,
        r.is_some() && !plugin ==> r.unwrap().text.permits(r.unwrap().entry,1),
        r.is_some() && app ==> r.unwrap().ro.inside(r.unwrap().interp),
        r.is_some() && !app ==> r.unwrap().interp.lo==0
{
    if base<PAGE || base%PAGE!=0 || base>usize::MAX-64 {return None;}
    let h=unsafe {ehdr(base)};
    if h.ident & 0x00ff_ffff_ffff_ffff != 0x0001_0102_464c_457f ||
       h.kind!=3 || h.machine!=MACHINE || h.version!=1 || h.ehsize!=64 ||
       h.phoff!=64 || h.phentsize!=56 || h.phnum==0 || h.entry>usize::MAX-base {return None;}
    let count=h.phnum as usize;
    let table=Span::at(base,64,count*56);
    if table.lo==0 {return None;}
    if plugin && (app || h.entry!=0) {return None;}
    let entry=if plugin {0usize} else {base+h.entry};
    let mut ro=Span::empty();
    let mut text=Span::empty();
    let mut constants=Span::empty();
    let mut data=Span::empty();
    let mut dynamic=Span::empty();
    let mut locked=Span::empty();
    let mut interp=Span::empty();
    let mut seen_tls=false;
    let mut tls=Template{start:0,files:0,memory:0,align:1};
    let mut at=table.lo;
    while at<table.hi
        invariant table.valid(),table.lo<=at<=table.hi
        decreases table.hi-at
    {
        if table.hi-at<56 {return None;}
        let p=unsafe {phdr(table,at)};
        let w=Span::at(base,p.vaddr,p.memsz);
        match p.typ {
            1 => {
                if w.lo==0 || p.filesz>p.memsz || p.vaddr%PAGE!=p.offset%PAGE {return None;}
                if p.flags==4 && p.vaddr==0 {
                    if p.offset!=0 || ro.lo!=0 || p.memsz!=p.filesz {return None;}
                    ro=w;
                } else if p.flags==5 {
                    if text.lo!=0 || p.memsz!=p.filesz {return None;}
                    text=w;
                } else if p.flags==4 {
                    if constants.lo!=0 || p.memsz!=p.filesz {return None;}
                    constants=w;
                } else if p.flags==6 {
                    if data.lo!=0 {return None;}
                    data=w;
                } else {return None;}
            }
            2=>{
                if dynamic.lo!=0 || w.lo==0 || p.filesz!=p.memsz {return None;}
                dynamic=w;
            }
            3=>{
                if !app || interp.lo!=0 || w.lo==0 || p.filesz!=p.memsz {return None;}
                interp=w;
            }
            7=>{
                if (!app && !plugin) || seen_tls || p.filesz>p.memsz {return None;}
                if p.memsz!=0 {
                    if w.lo==0 {return None;}
                    tls=Template{start:w.lo,files:p.filesz,memory:p.memsz,align:if p.align==0 {1} else {p.align}};
                }
                seen_tls=true;
            }
            0x6474e552=>{
                if locked.lo!=0 || w.lo==0 {return None;}
                locked=w;
            }
            0x6474e551 if p.flags&1!=0=>{return None;},
            _=>{}
        }
        at+=56;
    }
    let protection=locked;
    #[allow(clippy::question_mark)]
    let Some(locked)=relro_bytes(data,protection,app,plugin) else {return None;};
    if ro.lo!=base || !ro.contains(table) || text.lo==0 || text.hi<=text.lo || (!plugin && !text.has(entry,1)) ||
       ro.hi>text.lo || text.hi>data.lo ||
       (constants.lo!=0 && (text.hi>constants.lo || constants.hi>data.lo)) ||
       !locked.contains(dynamic) || (dynamic.hi-dynamic.lo)%16!=0 ||
       (app && !ro.contains(interp)) || (!app && interp.lo!=0) {return None;}
    if tls.memory!=0 && !tls.validate(locked) {return None;}
    Some(Image{tls,base,phdr:table,count,entry,ro,text,constants,data,dynamic,locked,protection,interp})
}
}
const _: () = {
    assert!(core::mem::size_of::<Header>() == 64);
    assert!(core::mem::size_of::<Program>() == 56);
    assert!(core::mem::size_of::<Dyn>() == 16);
    assert!(core::mem::size_of::<Sym>() == 24);
    assert!(core::mem::size_of::<Rela>() == 24);
};

verus! {
#[derive(Copy,Clone)]
pub struct Vdso {pub table:Span,pub count:u16,pub image:Span}

// The kernel may omit AT_SYSINFO_EHDR. We only expose its mapping and
// program-header bounds, never load a dependency or dispatch through it.
#[allow(clippy::manual_is_multiple_of)]
pub unsafe fn vdso(base:usize)->(r:Option<Vdso>)
    ensures r.is_some() ==> {
        let x=r.unwrap();
        &&& x.image.lo==base && x.image.inside(x.table)
        &&& x.table.lo as int==base as int+64
        &&& x.table.hi as int==base as int+64+x.count as int*56
    }
{
    if base<PAGE || base%PAGE!=0 || base>usize::MAX-64 {return None;}
    let h=unsafe {ehdr(base)};
    if h.ident & 0x00ff_ffff_ffff_ffff != 0x0001_0102_464c_457f ||
       h.kind!=3 || h.machine!=MACHINE || h.version!=1 || h.ehsize!=64 ||
       h.phoff!=64 || h.phentsize!=56 || h.phnum==0 {return None;}
    let table=Span::at(base,64,(h.phnum as usize)*56);
    if table.lo==0 {return None;}
    let mut at=table.lo;
    while at<table.hi
        invariant
            table.valid(),table.lo<=at<=table.hi,
            table.lo as int==base as int+64,
            table.hi as int==base as int+64+h.phnum as int*56
        decreases table.hi-at
    {
        if table.hi-at<56 {return None;}
        let p=unsafe {phdr(table,at)};
        if p.typ==1 && p.vaddr==0 && p.offset==0 {
            let image=Span::at(base,0,p.memsz);
            if image.lo==base && image.contains(table) {return Some(Vdso{image,table,count:h.phnum});}
            return None;
        }
        at+=56;
    }
    None
}
}

verus! {
pub unsafe fn vdso_dynamic(view:Vdso)->(r:usize)
    ensures r!=0 ==> view.image.permits(r,16)
{
    let mut at=view.table.lo;
    while at<view.table.hi
        decreases view.table.hi-at
    {
        if !view.table.has(at,56) {return 0;}
        let p=unsafe {phdr(view.table,at)};
        if p.typ==2 {
            let w=Span::at(view.image.lo,p.vaddr,p.memsz);
            if !view.image.contains(w) || p.memsz<16 {return 0;}
            return w.lo;
        }
        at+=56;
    }
    0
}
}
