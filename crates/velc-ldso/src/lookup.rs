//! Symbol search in one object, the global scope or a dependency list.
use super::object::{Dso, Sym};
use super::tables::{Wanted, image, string, without64};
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

/// Compare two C strings.
pub(crate) unsafe fn same(a: *const c_char, b: *const c_char) -> bool {
    // SAFETY: the caller has two strings.
    let ((n, left), (m, right)) = unsafe { (string(a), string(b)) };
    super::memory::same(a, 0, n, left, b, 0, m, right)
}

pub(crate) struct Query {
    wanted: Wanted,
    defined: bool,
}
impl Query {
    /// `defined` rejects undefined entries that carry a canonical address.
    pub(crate) unsafe fn new(name: *const c_char, defined: bool) -> Query {
        // SAFETY: the caller has a string, which outlives the query.
        let (n, text) = unsafe { string(name) };
        Query {
            wanted: Wanted::new(name, n, text),
            defined,
        }
    }
    pub(crate) unsafe fn one(&self, dso: *mut Dso) -> Definition {
        // SAFETY: the object is recorded, and the name is still there.
        let (tables, image, (n, text)) = unsafe {
            let tables = &(*dso).tables;
            (tables, image(tables), string(self.wanted.name))
        };
        let sym = self.wanted.find(tables, self.defined, n, text, image);
        if sym.is_null() {
            return Definition::NONE;
        }
        Definition { sym, dso }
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
            if first.found() {
                return first;
            }
            let deps = if (*dso).all.made() {
                &(*dso).all
            } else {
                &(*dso).deps
            };
            let mut i = 0;
            while let Some(dep) = deps.item(i) {
                let found = self.one(dep);
                if found.found() {
                    return found;
                }
                i += 1;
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
        let (n, text) = string(name);
        match without64(NAMES, name, n, text) {
            // The entry ends with a zero byte, so it is a string.
            Some(at) => Query::new(NAMES.as_ptr().add(at), true).global(libc),
            None => Definition::NONE,
        }
    }
}
