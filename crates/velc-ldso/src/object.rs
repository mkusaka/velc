//! Loaded objects and the ELF records they are described by.
use super::machine;
pub(crate) use super::mapping::{Ehdr, PT_DYNAMIC, PT_INTERP, PT_LOAD, PT_TLS};
use super::records;
pub(crate) use super::records::{Headers, Pairs, Phdr, Tags};
use super::shelf::Shelf;
use super::tables::Tables;
pub(crate) use super::tables::{STT_TLS, Sym};
use core::ffi::c_char;
use core::ptr;

const _: () = assert!(size_of::<Sym>() == 24);
pub(crate) const PT_PHDR: u32 = 6;
pub(crate) const STB_WEAK: u8 = 2;

pub(crate) mod dt {
    pub(crate) const NEEDED: usize = 1;
    pub(crate) const PLTRELSZ: usize = 2;
    pub(crate) const HASH: usize = 4;
    pub(crate) const STRTAB: usize = 5;
    pub(crate) const SYMTAB: usize = 6;
    pub(crate) const RELA: usize = 7;
    pub(crate) const RELASZ: usize = 8;
    pub(crate) const INIT: usize = 12;
    pub(crate) const FINI: usize = 13;
    pub(crate) const RPATH: usize = 15;
    pub(crate) const REL: usize = 17;
    pub(crate) const RELSZ: usize = 18;
    pub(crate) const PLTREL: usize = 20;
    pub(crate) const DEBUG: usize = 21;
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

pub(crate) type Dynamic = Tags<{ dt::COUNT }>;

/// The first value of a tag of a dynamic section or an auxiliary vector.
pub(crate) unsafe fn search(at: *const usize, key: usize) -> Option<usize> {
    // SAFETY: the caller has a vector that ends with a tag of zero.
    records::search(unsafe { Pairs::new(at) }, key)
}

#[derive(Clone, Copy)]
pub(crate) struct Tls {
    pub image: usize,
    pub files: usize,
    pub size: usize,
    pub align: usize,
    pub offset: usize,
}

/// The address in memory that a file means by `vaddr`.
pub(crate) fn pointer<T>(base: usize, vaddr: usize) -> *mut T {
    ptr::with_exposed_provenance_mut(base.wrapping_add(vaddr))
}

/// The first five fields are the public `struct link_map`.
///
/// Once an object is in the list, other pointers reach it too: a symbol search
/// of the same thread, and other threads that hold another lock or, in
/// `dl_iterate_phdr`, none. So after startup nobody borrows a listed object
/// as a whole. Fields are used through the pointer, and references go to single
/// fields.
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
    pub tables: Tables,
    pub syms_next: *mut Dso,
    pub lazy_next: *mut Dso,
    /// Offset, information and addend of imports that wait for a later load.
    pub lazy: Shelf<[usize; 3]>,
    pub map: usize,
    pub map_len: usize,
    pub device: u64,
    pub inode: u64,
    pub relocated: bool,
    pub constructed: bool,
    pub kernel_mapped: bool,
    pub mark: bool,
    pub bfs_built: bool,
    /// Direct dependencies in DT_NEEDED order.
    pub deps: Shelf<*mut Dso>,
    /// All dependencies in breadth-first order, once a handle needs them.
    pub all: Shelf<*mut Dso>,
    pub needed_by: *mut Dso,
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
    /// The loaded segments, on machines where files are checked.
    pub spans: machine::Spans,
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
        tables: Tables {
            syms: ptr::null(),
            strings: ptr::null(),
            hash: ptr::null(),
            ghash: ptr::null(),
            versym: ptr::null(),
        },
        syms_next: ptr::null_mut(),
        lazy_next: ptr::null_mut(),
        lazy: Shelf::none(),
        map: 0,
        map_len: 0,
        device: 0,
        inode: 0,
        relocated: false,
        constructed: false,
        kernel_mapped: false,
        mark: false,
        bfs_built: false,
        deps: Shelf::none(),
        all: Shelf::none(),
        needed_by: ptr::null_mut(),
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
        spans: machine::no_spans(),
    };

    pub(crate) fn at<T>(&self, vaddr: usize) -> *mut T {
        pointer(self.base, vaddr)
    }
    pub(crate) unsafe fn tags(this: *const Dso) -> Dynamic {
        // SAFETY: the dynamic section of a recorded object.
        Tags::read(unsafe { Pairs::new((*this).dynv) })
    }
    pub(crate) unsafe fn decode(&mut self) {
        unsafe {
            let d = Dso::tags(self);
            self.tables.syms = self.at(d.get(dt::SYMTAB));
            self.tables.strings = self.at(d.get(dt::STRTAB));
            if d.has(dt::HASH) {
                self.tables.hash = self.at(d.get(dt::HASH));
            }
            if d.has(dt::RPATH) {
                self.rpath_orig = self.tables.string(d.get(dt::RPATH));
            }
            if d.has(dt::RUNPATH) {
                self.rpath_orig = self.tables.string(d.get(dt::RUNPATH));
            }
            if let Some(v) = search(self.dynv, dt::GNU_HASH) {
                self.tables.ghash = self.at(v);
            }
            if let Some(v) = search(self.dynv, dt::VERSYM) {
                self.tables.versym = self.at(v);
            }
        }
    }
    /// The program headers as visited by every walk over an object.
    pub(crate) unsafe fn headers(this: *const Dso) -> Headers<'static> {
        // SAFETY: the owner recorded a mapped, permanent program header table.
        unsafe { Headers::of_image((*this).phdr, (*this).phnum, (*this).phentsize) }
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
