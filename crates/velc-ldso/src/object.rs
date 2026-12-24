//! Loaded objects and the ELF records they are described by.
use super::plan;
use core::ffi::c_char;
use core::ptr;

#[repr(C)]
pub(crate) struct Ehdr {
    pub ident: [u8; 16],
    pub kind: u16,
    pub machine: u16,
    pub version: u32,
    pub entry: usize,
    pub phoff: usize,
    pub shoff: usize,
    pub flags: u32,
    pub ehsize: u16,
    pub phentsize: u16,
    pub phnum: u16,
    pub rest: [u16; 3],
}
#[repr(C)]
pub(crate) struct Phdr {
    pub kind: u32,
    pub flags: u32,
    pub offset: usize,
    pub vaddr: usize,
    pub paddr: usize,
    pub filesz: usize,
    pub memsz: usize,
    pub align: usize,
}
#[repr(C)]
pub(crate) struct Sym {
    pub name: u32,
    pub info: u8,
    pub other: u8,
    pub shndx: u16,
    pub value: usize,
    pub size: usize,
}
const _: () = {
    assert!(size_of::<Ehdr>() == 64);
    assert!(size_of::<Phdr>() == 56);
    assert!(size_of::<Sym>() == 24);
};
impl Sym {
    pub(crate) fn kind(&self) -> u8 {
        self.info & 15
    }
    pub(crate) fn bind(&self) -> u8 {
        self.info >> 4
    }
    /// NOTYPE, OBJECT, FUNC, COMMON or TLS; GLOBAL, WEAK or GNU_UNIQUE.
    pub(crate) fn visible(&self) -> bool {
        const TYPES: u32 = 1 | 1 << 1 | 1 << 2 | 1 << 5 | 1 << 6;
        const BINDS: u32 = 1 << 1 | 1 << 2 | 1 << 10;
        TYPES >> self.kind() & 1 != 0 && BINDS >> self.bind() & 1 != 0
    }
}

pub(crate) const PT_LOAD: u32 = 1;
pub(crate) const PT_DYNAMIC: u32 = 2;
pub(crate) const PT_INTERP: u32 = 3;
pub(crate) const PT_PHDR: u32 = 6;
pub(crate) const PT_TLS: u32 = 7;
pub(crate) const PT_GNU_STACK: u32 = 0x6474_e551;
pub(crate) const PT_GNU_RELRO: u32 = 0x6474_e552;
pub(crate) const STT_TLS: u8 = 6;
pub(crate) const STB_LOCAL: u8 = 0;
pub(crate) const STB_WEAK: u8 = 2;

pub(crate) mod dt {
    pub(crate) const NEEDED: usize = 1;
    pub(crate) const PLTRELSZ: usize = 2;
    pub(crate) const HASH: usize = 4;
    pub(crate) const STRTAB: usize = 5;
    pub(crate) const SYMTAB: usize = 6;
    pub(crate) const RELA: usize = 7;
    pub(crate) const RELASZ: usize = 8;
    pub(crate) const FINI: usize = 13;
    pub(crate) const RPATH: usize = 15;
    pub(crate) const REL: usize = 17;
    pub(crate) const RELSZ: usize = 18;
    pub(crate) const PLTREL: usize = 20;
    pub(crate) const DEBUG: usize = 21;
    pub(crate) const TEXTREL: usize = 22;
    pub(crate) const JMPREL: usize = 23;
    pub(crate) const BIND_NOW: usize = 24;
    pub(crate) const INIT_ARRAY: usize = 25;
    pub(crate) const FINI_ARRAY: usize = 26;
    pub(crate) const INIT_ARRAYSZ: usize = 27;
    pub(crate) const FINI_ARRAYSZ: usize = 28;
    pub(crate) const RUNPATH: usize = 29;
    pub(crate) const FLAGS: usize = 30;
    pub(crate) const RELRSZ: usize = 35;
    pub(crate) const RELR: usize = 36;
    pub(crate) const COUNT: usize = 37;
    pub(crate) const GNU_HASH: usize = 0x6fff_fef5;
    pub(crate) const VERSYM: usize = 0x6fff_fff0;
    pub(crate) const FLAGS_1: usize = 0x6fff_fffb;
}

/// A tag/value vector: the dynamic section or the kernel's auxiliary vector.
pub(crate) struct Tags<const N: usize> {
    present: u64,
    values: [usize; N],
}
impl<const N: usize> Tags<N> {
    pub(crate) unsafe fn read(mut at: *const usize) -> Self {
        let mut out = Tags {
            present: 0,
            values: [0; N],
        };
        loop {
            let key = unsafe { at.read() };
            if key == 0 {
                return out;
            }
            if let Some(slot) = out.values.get_mut(key) {
                *slot = unsafe { at.add(1).read() };
                out.present |= 1 << (key & 63);
            }
            at = unsafe { at.add(2) };
        }
    }
    pub(crate) fn get(&self, key: usize) -> usize {
        self.values.get(key).copied().unwrap_or(0)
    }
    pub(crate) fn has(&self, key: usize) -> bool {
        key < N && self.present >> (key & 63) & 1 != 0
    }
}
pub(crate) type Dynamic = Tags<{ dt::COUNT }>;

pub(crate) unsafe fn search(mut at: *const usize, key: usize) -> Option<usize> {
    loop {
        match unsafe { at.read() } {
            0 => return None,
            k if k == key => return Some(unsafe { at.add(1).read() }),
            _ => at = unsafe { at.add(2) },
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Tls {
    pub image: usize,
    pub files: usize,
    pub size: usize,
    pub align: usize,
    pub offset: usize,
}

/// The first five fields are the public `struct link_map`.
#[repr(C)]
pub(crate) struct Dso {
    pub base: usize,
    pub name: *const c_char,
    pub dynv: *mut usize,
    pub next: *mut Dso,
    pub prev: *mut Dso,

    pub phdr: *const Phdr,
    pub phnum: usize,
    pub phentsize: usize,
    pub syms: *const Sym,
    pub strings: *const c_char,
    pub hash: *const u32,
    pub ghash: *const u32,
    pub versym: *const i16,
    pub syms_next: *mut Dso,
    pub lazy_next: *mut Dso,
    pub lazy: *mut [usize; 3],
    pub lazy_count: usize,
    pub map: usize,
    pub map_len: usize,
    pub device: u64,
    pub inode: u64,
    pub relocated: bool,
    pub constructed: bool,
    pub kernel_mapped: bool,
    pub mark: bool,
    pub bfs_built: bool,
    /// Direct dependencies in DT_NEEDED order, null-terminated.
    pub deps: *mut *mut Dso,
    /// All dependencies in breadth-first order, once a handle needs them.
    pub all: *mut *mut Dso,
    pub needed_by: *mut Dso,
    pub direct: usize,
    pub next_dep: usize,
    /// Thread record running the constructors; `usize::MAX` after a fork
    /// that left the running thread behind.
    pub visitor: usize,
    pub rpath_orig: *const c_char,
    pub rpath: *const c_char,
    pub tls: Tls,
    pub tls_id: usize,
    pub relro: (usize, usize),
    pub descriptors: *mut Descriptor,
    pub fini_next: *mut Dso,
    pub shortname: *const c_char,
}
/// Argument of a dynamic TLS descriptor, in the order the resolver reads it.
#[repr(C)]
pub(crate) struct Descriptor {
    pub slot: usize,
    pub id: usize,
    pub offset: usize,
    pub next: *mut Descriptor,
}

impl Dso {
    pub(crate) const EMPTY: Dso = Dso {
        base: 0,
        name: ptr::null(),
        dynv: ptr::null_mut(),
        next: ptr::null_mut(),
        prev: ptr::null_mut(),
        phdr: ptr::null(),
        phnum: 0,
        phentsize: 0,
        syms: ptr::null(),
        strings: ptr::null(),
        hash: ptr::null(),
        ghash: ptr::null(),
        versym: ptr::null(),
        syms_next: ptr::null_mut(),
        lazy_next: ptr::null_mut(),
        lazy: ptr::null_mut(),
        lazy_count: 0,
        map: 0,
        map_len: 0,
        device: 0,
        inode: 0,
        relocated: false,
        constructed: false,
        kernel_mapped: false,
        mark: false,
        bfs_built: false,
        deps: ptr::null_mut(),
        all: ptr::null_mut(),
        needed_by: ptr::null_mut(),
        direct: 0,
        next_dep: 0,
        visitor: 0,
        rpath_orig: ptr::null(),
        rpath: ptr::null(),
        tls: Tls {
            image: 0,
            files: 0,
            size: 0,
            align: 0,
            offset: 0,
        },
        tls_id: 0,
        relro: (0, 0),
        descriptors: ptr::null_mut(),
        fini_next: ptr::null_mut(),
        shortname: ptr::null(),
    };

    pub(crate) fn at<T>(&self, vaddr: usize) -> *mut T {
        ptr::with_exposed_provenance_mut(self.base.wrapping_add(vaddr))
    }
    pub(crate) unsafe fn tags(&self) -> Dynamic {
        unsafe { Tags::read(self.dynv) }
    }
    pub(crate) unsafe fn string(&self, offset: usize) -> *const c_char {
        unsafe { self.strings.add(offset) }
    }
    pub(crate) unsafe fn decode(&mut self) {
        unsafe {
            let d = self.tags();
            self.syms = self.at(d.get(dt::SYMTAB));
            self.strings = self.at(d.get(dt::STRTAB));
            if d.has(dt::HASH) {
                self.hash = self.at(d.get(dt::HASH));
            }
            if d.has(dt::RPATH) {
                self.rpath_orig = self.string(d.get(dt::RPATH));
            }
            if d.has(dt::RUNPATH) {
                self.rpath_orig = self.string(d.get(dt::RUNPATH));
            }
            if let Some(v) = search(self.dynv, dt::GNU_HASH) {
                self.ghash = self.at(v);
            }
            if let Some(v) = search(self.dynv, dt::VERSYM) {
                self.versym = self.at(v);
            }
        }
    }
    /// The program headers as visited by every walk over an object.
    pub(crate) unsafe fn headers(&self) -> Headers {
        Headers {
            at: self.phdr.cast(),
            left: self.phnum,
            step: self.phentsize,
        }
    }
    pub(crate) unsafe fn note_relro(&mut self, p: &Phdr, page: usize) {
        self.relro = (
            plan::floor(p.vaddr, page),
            plan::floor(p.vaddr.wrapping_add(p.memsz), page),
        );
    }
    /// Number of dynamic symbols, from whichever hash table exists.
    pub(crate) unsafe fn symbol_count(&self) -> usize {
        unsafe {
            if !self.hash.is_null() {
                return self.hash.add(1).read() as usize;
            }
            if self.ghash.is_null() {
                return 0;
            }
            let g = self.ghash;
            let (nbuckets, first, bloom) = (g.read(), g.add(1).read(), g.add(2).read());
            let buckets = g.add(4 + bloom as usize * 2);
            let mut last = 0;
            for i in 0..nbuckets as usize {
                last = last.max(buckets.add(i).read());
            }
            if last == 0 {
                return 0;
            }
            let chains = buckets.add(nbuckets as usize);
            while chains.add((last.wrapping_sub(first)) as usize).read() & 1 == 0 {
                last = last.wrapping_add(1);
            }
            last as usize + 1
        }
    }
}

pub(crate) struct Headers {
    pub at: *const u8,
    pub left: usize,
    pub step: usize,
}
impl Iterator for Headers {
    type Item = &'static Phdr;
    fn next(&mut self) -> Option<&'static Phdr> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let now = self.at;
        self.at = now.wrapping_add(self.step);
        // SAFETY: the owner recorded a mapped, permanent program header table.
        Some(unsafe { &*now.cast::<Phdr>() })
    }
}

/// Walk a list of objects linked through `next`.
pub(crate) struct Chain(pub *mut Dso);
impl Iterator for Chain {
    type Item = *mut Dso;
    fn next(&mut self) -> Option<*mut Dso> {
        let now = self.0;
        if now.is_null() {
            return None;
        }
        // SAFETY: published objects are never freed.
        self.0 = unsafe { (*now).next };
        Some(now)
    }
}
