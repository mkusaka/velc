//! Symbol search in one object, the global scope or a dependency list.
use super::object::{Dso, STT_TLS, Sym};
use super::plan;
use core::ffi::c_char;
use core::ptr;

#[derive(Clone, Copy)]
pub(crate) struct Definition {
    pub sym: *const Sym,
    pub dso: *mut Dso,
}
impl Definition {
    pub(crate) const NONE: Definition = Definition {
        sym: ptr::null(),
        dso: ptr::null_mut(),
    };
    pub(crate) fn found(&self) -> bool {
        !self.sym.is_null()
    }
    /// Run-time address of a non-TLS definition.
    pub(crate) unsafe fn address(&self) -> usize {
        unsafe { (*self.dso).base.wrapping_add((*self.sym).value) }
    }
}

pub(crate) unsafe fn same(a: *const c_char, b: *const c_char) -> bool {
    let mut i = 0;
    loop {
        let (x, y) = unsafe { (a.add(i).read(), b.add(i).read()) };
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
        i += 1;
    }
}

unsafe fn fold(name: *const c_char, start: u32, step: fn(u32, u8) -> u32) -> u32 {
    let mut h = start;
    let mut p = name.cast::<u8>();
    loop {
        match unsafe { p.read() } {
            0 => return h,
            c => h = step(h, c),
        }
        p = unsafe { p.add(1) };
    }
}

unsafe fn eligible(d: &Dso, i: u32, name: *const c_char) -> bool {
    unsafe {
        (d.versym.is_null() || d.versym.add(i as usize).read() >= 0)
            && same(name, d.string((*d.syms.add(i as usize)).name as usize))
    }
}

unsafe fn by_sysv(d: &Dso, h: u32, name: *const c_char) -> *const Sym {
    unsafe {
        if d.hash.is_null() {
            return ptr::null();
        }
        let n = d.hash.read();
        let mut i = d
            .hash
            .add(2 + h.checked_rem(n).unwrap_or(0) as usize)
            .read();
        while i != 0 {
            if eligible(d, i, name) {
                return d.syms.add(i as usize);
            }
            i = d.hash.add(2 + n as usize + i as usize).read();
        }
        ptr::null()
    }
}

unsafe fn by_gnu(d: &Dso, h: u32, name: *const c_char) -> *const Sym {
    unsafe {
        let g = d.ghash;
        let (n, first, words, shift) =
            (g.read(), g.add(1).read(), g.add(2).read(), g.add(3).read());
        let bloom = g.add(4).cast::<u64>();
        let word = bloom
            .add(((h / 64) & words.wrapping_sub(1)) as usize)
            .read();
        if word >> (h & 63) & word >> (h.wrapping_shr(shift) & 63) & 1 == 0 {
            return ptr::null();
        }
        let buckets = g.add(4 + words as usize * 2);
        let mut i = buckets.add(h.checked_rem(n).unwrap_or(0) as usize).read();
        if i == 0 {
            return ptr::null();
        }
        let chains = buckets.add(n as usize);
        loop {
            let other = chains.add(i.wrapping_sub(first) as usize).read();
            if (h | 1) == (other | 1) && eligible(d, i, name) {
                return d.syms.add(i as usize);
            }
            if other & 1 != 0 {
                return ptr::null();
            }
            i = i.wrapping_add(1);
        }
    }
}

pub(crate) struct Query {
    name: *const c_char,
    gnu: u32,
    sysv: u32,
    defined: bool,
}
impl Query {
    /// `defined` rejects undefined entries that carry a canonical address.
    pub(crate) unsafe fn new(name: *const c_char, defined: bool) -> Query {
        unsafe {
            Query {
                name,
                gnu: fold(name, 5381, plan::gnu_step),
                sysv: fold(name, 0, plan::sysv_step),
                defined,
            }
        }
    }
    pub(crate) unsafe fn one(&self, dso: *mut Dso) -> Definition {
        unsafe {
            let d = &*dso;
            let sym = if d.ghash.is_null() {
                by_sysv(d, self.sysv, self.name)
            } else {
                by_gnu(d, self.gnu, self.name)
            };
            if sym.is_null() {
                return Definition::NONE;
            }
            let s = &*sym;
            let tls = s.kind() == STT_TLS;
            if s.shndx == 0 && (self.defined || tls) || s.value == 0 && !tls || !s.visible() {
                return Definition::NONE;
            }
            Definition { sym, dso }
        }
    }
    /// Search the global scope from `dso` on.
    pub(crate) unsafe fn global(&self, mut dso: *mut Dso) -> Definition {
        while !dso.is_null() {
            let found = unsafe { self.one(dso) };
            if found.found() {
                return found;
            }
            dso = unsafe { (*dso).syms_next };
        }
        Definition::NONE
    }
    /// Search an object and then its breadth-first dependency list.
    pub(crate) unsafe fn tree(&self, dso: *mut Dso) -> Definition {
        unsafe {
            let first = self.one(dso);
            let mut deps = if (*dso).all.is_null() {
                (*dso).deps
            } else {
                (*dso).all
            };
            if first.found() || deps.is_null() {
                return first;
            }
            while !(*deps).is_null() {
                let found = self.one(*deps);
                if found.found() {
                    return found;
                }
                deps = deps.add(1);
            }
            Definition::NONE
        }
    }
}

/// Programs built against older headers import the `*64` names. The library
/// no longer exports them, but the interpreter still resolves them.
pub(crate) unsafe fn legacy64(name: *const c_char, libc: *mut Dso) -> Definition {
    const NAMES: &[u8] = b"aio_cancel\0aio_error\0aio_fsync\0aio_read\0aio_return\0\
        aio_suspend\0aio_write\0alphasort\0creat\0fallocate\0\
        fgetpos\0fopen\0freopen\0fseeko\0fsetpos\0fstat\0\
        fstatat\0fstatfs\0fstatvfs\0ftello\0ftruncate\0ftw\0\
        getdents\0getrlimit\0glob\0globfree\0lio_listio\0\
        lockf\0lseek\0lstat\0mkostemp\0mkostemps\0mkstemp\0\
        mkstemps\0mmap\0nftw\0open\0openat\0posix_fadvise\0\
        posix_fallocate\0pread\0preadv\0prlimit\0pwrite\0\
        pwritev\0readdir\0scandir\0sendfile\0setrlimit\0\
        stat\0statfs\0statvfs\0tmpfile\0truncate\0versionsort\0\
        __fxstat\0__fxstatat\0__lxstat\0__xstat\0\0";
    unsafe {
        if same(name, c"readdir64_r".as_ptr()) {
            return Query::new(c"readdir_r".as_ptr(), true).global(libc);
        }
        let mut n = 0;
        while n < 18 && name.add(n).read() != 0 {
            n += 1;
        }
        if n < 2 || name.add(n).read() != 0 {
            return Definition::NONE;
        }
        let stem = n - 2;
        if name.add(stem).read() != b'6' || name.add(stem + 1).read() != b'4' {
            return Definition::NONE;
        }
        let mut entry = NAMES.as_ptr();
        while entry.read() != 0 {
            let mut i = 0;
            while i < stem && entry.add(i).read() == name.add(i).read() {
                i += 1;
            }
            // A mismatch leaves the terminator check to the plain skip below.
            if i == stem && entry.add(i).read() == 0 {
                return Query::new(entry.cast(), true).global(libc);
            }
            while entry.read() != 0 {
                entry = entry.add(1);
            }
            entry = entry.add(1);
        }
        Definition::NONE
    }
}
