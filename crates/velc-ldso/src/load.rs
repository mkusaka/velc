//! Finding, mapping and recording objects and their dependencies.
use super::lookup::{Query, same};
use super::object::*;
use super::plan;
use super::state::*;
use core::ffi::{CStr, c_char, c_int, c_void};
use core::ptr;

const NAME_MAX: usize = 255;
const PATH_MAX: usize = 4096;
const CLOEXEC: c_int = 0o2000000;
const ENOENT: c_int = 2;
const EINTR: c_int = 4;
const ENOEXEC: c_int = 8;
const EACCES: c_int = 13;
const EBUSY: c_int = 16;
const ENOTDIR: c_int = 20;
const EINVAL: c_int = 22;
const ENAMETOOLONG: c_int = 36;
const ENOSYS: c_int = 38;
const FAILED: usize = usize::MAX;
const PRIVATE: c_int = 2;
const FIXED: c_int = 0x10;
const ANONYMOUS: c_int = 0x20;

unsafe extern "C" {
    fn __velc_open_plain(path: *const c_char, flags: c_int, mode: u32) -> c_int;
    fn __velc_close_plain(fd: c_int) -> c_int;
    fn __velc_read_plain(fd: c_int, buf: *mut c_void, len: usize) -> isize;
    fn pread(fd: c_int, buf: *mut c_void, len: usize, offset: i64) -> isize;
    fn mmap(at: usize, len: usize, prot: c_int, flags: c_int, fd: c_int, offset: i64) -> usize;
    fn munmap(at: usize, len: usize) -> c_int;
    fn mprotect(at: usize, len: usize, prot: c_int) -> c_int;
    fn fstat(fd: c_int, out: *mut Stat) -> c_int;
    fn readlink(path: *const c_char, out: *mut c_char, len: usize) -> isize;
    fn snprintf(out: *mut c_char, len: usize, format: *const c_char, ...) -> c_int;
    fn strlen(s: *const c_char) -> usize;
    fn pthread_getattr_default_np(attr: *mut Attr) -> c_int;
    fn pthread_setattr_default_np(attr: *const Attr) -> c_int;
}

/// `struct stat`: device, inode and size have these places on both targets.
#[repr(C)]
struct Stat {
    device: u64,
    inode: u64,
    other: [u64; 4],
    size: i64,
    rest: [u64; 11],
}
#[repr(C)]
struct Attr([usize; 7]);

unsafe fn text(s: *const c_char) -> &'static [u8] {
    unsafe { CStr::from_ptr(s) }.to_bytes()
}
unsafe fn after_slash(s: *const c_char) -> *const c_char {
    let bytes = unsafe { text(s) };
    let at = bytes.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1);
    unsafe { s.add(at) }
}

/// A stack size request in PT_GNU_STACK raises the default for new threads.
unsafe fn stack_request(p: &Phdr) {
    const LIMIT: usize = 8 << 20;
    if unsafe { STATE.runtime } {
        return;
    }
    let mut attr = Attr([0; 7]);
    unsafe {
        pthread_getattr_default_np(&raw mut attr);
        if p.memsz > attr.0[0] {
            attr.0[0] = p.memsz.min(LIMIT);
            pthread_setattr_default_np(&raw const attr);
        }
    }
}

/// Describe an object that the kernel mapped.
pub(crate) unsafe fn kernel_mapped(d: *mut Dso) {
    unsafe {
        let d = &mut *d;
        let (mut low, mut high) = (usize::MAX, 0);
        for p in d.headers() {
            match p.kind {
                PT_DYNAMIC => d.dynv = d.at(p.vaddr),
                PT_GNU_RELRO => d.note_relro(p, STATE.page),
                PT_GNU_STACK => stack_request(p),
                PT_LOAD => {
                    low = low.min(p.vaddr);
                    high = high.max(p.vaddr.wrapping_add(p.memsz));
                }
                _ => {}
            }
        }
        let low = plan::floor(low, STATE.page);
        let high = plan::ceil(high, STATE.page).unwrap_or(low);
        d.map = d.base.wrapping_add(low);
        d.map_len = high.wrapping_sub(low);
        d.kernel_mapped = true;
    }
}

pub(crate) unsafe fn unmap(d: &Dso) {
    if d.map != 0 && d.map_len != 0 {
        unsafe { munmap(d.map, d.map_len) };
    }
}

fn protection(p: &Phdr) -> c_int {
    // PF_X, PF_W, PF_R to PROT_READ, PROT_WRITE, PROT_EXEC.
    ((p.flags >> 2 & 1) | (p.flags & 2) | (p.flags & 1) << 2) as c_int
}

/// Map the file into fresh address space. On failure errno tells why, and
/// nothing stays mapped. Returns the entry point's run-time address.
pub(crate) unsafe fn map(fd: c_int, d: &mut Dso) -> Option<usize> {
    unsafe {
        let mut separate = ptr::null_mut::<u8>();
        let done = map_with(fd, d, &mut separate);
        let saved = errno();
        release(separate);
        if done.is_none() {
            unmap(d);
            d.map = 0;
        }
        set_errno(saved);
        done
    }
}
unsafe fn map_with(fd: c_int, d: &mut Dso, separate: &mut *mut u8) -> Option<usize> {
    const HEAD: usize = 960;
    let mut buf = [0u64; HEAD / 8];
    let page = unsafe { STATE.page };
    let refuse = || {
        set_errno(ENOEXEC);
        None
    };
    unsafe {
        let bytes = buf.as_mut_ptr().cast::<u8>();
        let got = __velc_read_plain(fd, bytes.cast(), HEAD);
        if got < 0 {
            return None;
        }
        let e = &*bytes.cast::<Ehdr>();
        if (got as usize) < size_of::<Ehdr>() || (e.kind != 3 && e.kind != 2) {
            return refuse();
        }
        let (kind, entry, phoff, phnum) = (e.kind, e.entry, e.phoff, e.phnum as usize);
        let step = e.phentsize as usize;
        let size = step * phnum;
        let table = if size > HEAD - size_of::<Ehdr>()
            || phoff.checked_add(size).is_none_or(|end| end > got as usize)
        {
            *separate = zeroed(size);
            if separate.is_null() {
                return None;
            }
            let n = pread(fd, separate.cast(), size, phoff as i64);
            if n < 0 {
                return None;
            }
            if n as usize != size {
                return refuse();
            }
            separate.cast_const()
        } else {
            bytes.add(phoff).cast_const()
        };
        let headers = || Headers {
            at: table,
            left: phnum,
            step,
        };
        let (mut low, mut high, mut first) = (usize::MAX, 0, None);
        let (mut dynamic, mut tls) = (0, 0);
        for p in headers() {
            match p.kind {
                PT_DYNAMIC => dynamic = p.vaddr,
                PT_TLS => {
                    tls = p.vaddr;
                    d.tls.align = p.align;
                    d.tls.files = p.filesz;
                    d.tls.size = p.memsz;
                }
                PT_GNU_RELRO => d.note_relro(p, page),
                PT_GNU_STACK => stack_request(p),
                PT_LOAD => {
                    if p.vaddr < low {
                        low = p.vaddr;
                        first = Some(p);
                    }
                    high = high.max(p.vaddr.wrapping_add(p.memsz));
                }
                _ => {}
            }
        }
        let Some(first) = first else { return refuse() };
        if dynamic == 0 {
            return refuse();
        }
        let low = plan::floor(low, page);
        let Some(high) = plan::ceil(high, page) else {
            return refuse();
        };
        // Reserve the whole range with the first segment's file mapping. The
        // part past the end of the file is replaced or never touched.
        let offset = plan::floor(first.offset, page);
        let len = high.wrapping_sub(low).wrapping_add(offset);
        let at = mmap(low, len, protection(first), PRIVATE, fd, offset as i64);
        if at == FAILED {
            return None;
        }
        d.map = at;
        d.map_len = len;
        if kind != 3 && low != 0 && at != low {
            set_errno(EBUSY);
            return None;
        }
        d.base = at.wrapping_sub(low);
        d.phdr = ptr::null();
        d.phnum = 0;
        for p in headers().filter(|p| p.kind == PT_LOAD) {
            if d.phdr.is_null() && phoff >= p.offset && phoff + size <= p.offset + p.filesz {
                d.phdr = d.at(p.vaddr + (phoff - p.offset));
                d.phnum = phnum;
                d.phentsize = step;
            }
            let start = plan::floor(p.vaddr, page);
            let Some(stop) = plan::ceil(p.vaddr.wrapping_add(p.memsz), page) else {
                return refuse();
            };
            let prot = protection(p);
            // The lowest segment is already mapped.
            if start != low
                && stop > start
                && mmap(
                    d.base.wrapping_add(start),
                    stop - start,
                    prot,
                    PRIVATE | FIXED,
                    fd,
                    plan::floor(p.offset, page) as i64,
                ) == FAILED
            {
                return None;
            }
            if p.memsz > p.filesz && p.flags & 2 != 0 {
                let data = p.vaddr + p.filesz;
                let whole = plan::ceil(data, page).unwrap_or(data);
                ptr::write_bytes(d.at::<u8>(data), 0, whole - data);
                if whole < stop
                    && mmap(
                        d.base.wrapping_add(whole),
                        stop - whole,
                        prot,
                        PRIVATE | FIXED | ANONYMOUS,
                        -1,
                        0,
                    ) == FAILED
                {
                    return None;
                }
            }
        }
        d.dynv = d.at(dynamic);
        if search(d.dynv, dt::TEXTREL).is_some()
            && mprotect(d.map, d.map_len, 7) != 0
            && errno() != ENOSYS
        {
            return None;
        }
        if d.tls.size != 0 {
            d.tls.image = d.base.wrapping_add(tls);
        }
        Some(d.base.wrapping_add(entry))
    }
}

/// Outcome of a search along one path list.
enum Search {
    Open(c_int),
    Absent,
    /// An unexpected error: later lists must not be tried.
    Inhibit,
}

unsafe fn along(
    name: *const c_char,
    list: *const c_char,
    buf: &mut [u8; 2 * NAME_MAX + 2],
) -> Search {
    let mut rest = unsafe { text(list) };
    loop {
        let skip = rest
            .iter()
            .take_while(|c| matches!(c, b':' | b'\n'))
            .count();
        rest = rest.get(skip..).unwrap_or(&[]);
        if rest.is_empty() {
            return Search::Absent;
        }
        let len = rest
            .iter()
            .take_while(|c| !matches!(c, b':' | b'\n'))
            .count();
        if len > c_int::MAX as usize {
            return Search::Absent;
        }
        unsafe {
            let out = buf.as_mut_ptr().cast::<c_char>();
            let n = snprintf(
                out,
                buf.len(),
                c"%.*s/%s".as_ptr(),
                len as c_int,
                rest.as_ptr(),
                name,
            );
            if n >= 0 && (n as usize) < buf.len() {
                let fd = __velc_open_plain(out, CLOEXEC, 0);
                if fd >= 0 {
                    return Search::Open(fd);
                }
                if !matches!(errno(), ENOENT | ENOTDIR | EACCES | ENAMETOOLONG) {
                    return Search::Inhibit;
                }
            }
        }
        rest = rest.get(len..).unwrap_or(&[]);
    }
}

/// Expand `$ORIGIN` once. False means that the search must be abandoned.
unsafe fn fix_rpath(d: &mut Dso, buf: &mut [u8; 2 * NAME_MAX + 2]) -> bool {
    if !d.rpath.is_null() || d.rpath_orig.is_null() {
        return true;
    }
    unsafe {
        let raw = text(d.rpath_orig);
        let token = |rest: &[u8]| {
            if rest.starts_with(b"$ORIGIN") {
                7
            } else if rest.starts_with(b"${ORIGIN}") {
                9
            } else {
                0
            }
        };
        let (mut tokens, mut i) = (0usize, 0);
        while let Some(&c) = raw.get(i) {
            if c == b'$' {
                if token(raw.get(i..).unwrap_or(&[])) == 0 {
                    return true;
                }
                tokens += 1;
            }
            i += 1;
        }
        if tokens == 0 {
            d.rpath = d.rpath_orig;
            return true;
        }
        if tokens > isize::MAX as usize / PATH_MAX {
            return true;
        }
        let origin = if d.kernel_mapped {
            // The program's path is under the control of whoever ran it.
            if STATE.secure {
                return true;
            }
            let n = readlink(
                c"/proc/self/exe".as_ptr(),
                buf.as_mut_ptr().cast(),
                buf.len(),
            );
            if n < 0 {
                return matches!(errno(), ENOENT | ENOTDIR | EACCES);
            }
            match buf.get(..n as usize) {
                Some(link) if link.len() < buf.len() => link,
                _ => return true,
            }
        } else {
            text(d.name)
        };
        // A program started through the interpreter may have a bare name.
        let origin = match origin.iter().rposition(|&c| c == b'/') {
            Some(at) => origin.get(..at).unwrap_or(&[]),
            None => b".",
        };
        if STATE.secure && origin.first() != Some(&b'/') {
            return true;
        }
        let out = zeroed::<u8>(raw.len() + tokens * origin.len() + 1);
        if out.is_null() {
            return false;
        }
        let (mut i, mut o) = (0, 0);
        while let Some(&c) = raw.get(i) {
            if c == b'$' {
                ptr::copy_nonoverlapping(origin.as_ptr(), out.add(o), origin.len());
                o += origin.len();
                i += token(raw.get(i..).unwrap_or(&[]));
            } else {
                out.add(o).write(c);
                o += 1;
                i += 1;
            }
        }
        d.rpath = out.cast();
        true
    }
}

/// The system search list, from the interpreter's configuration file.
unsafe fn system_path() -> *const c_char {
    const EMPTY: *const c_char = c"".as_ptr();
    unsafe {
        if !STATE.sys_path.is_null() {
            return STATE.sys_path;
        }
        // "/lib/ld-musl-aarch64.so.1" makes the prefix empty, and
        // "/opt/lib/ld-musl-aarch64.so.1" makes it "/opt".
        let own = text(LIBC.name);
        let mut prefix = 0;
        if own.first() == Some(&b'/') {
            let mut slashes = own.iter().enumerate().rev().filter(|(_, c)| **c == b'/');
            let _ = slashes.next();
            prefix = slashes.next().map_or(0, |(i, _)| i);
            if prefix >= PATH_MAX {
                prefix = 0;
            }
        }
        let mut file = [0u8; PATH_MAX + 32];
        snprintf(
            file.as_mut_ptr().cast(),
            file.len(),
            c"%.*s/etc/ld-musl-aarch64.path".as_ptr(),
            prefix as c_int,
            LIBC.name,
        );
        let fd = __velc_open_plain(file.as_ptr().cast(), CLOEXEC, 0);
        if fd >= 0 {
            let mut st: Stat = core::mem::zeroed();
            let size = if fstat(fd, &raw mut st) == 0 {
                st.size as usize
            } else {
                0
            };
            let store = zeroed::<c_char>(size.saturating_add(1));
            STATE.sys_path = store;
            if store.is_null() || !fill(fd, store.cast(), size) {
                release(store);
                STATE.sys_path = EMPTY;
            }
            __velc_close_plain(fd);
        } else if errno() != ENOENT {
            STATE.sys_path = EMPTY;
        }
        if STATE.sys_path.is_null() {
            STATE.sys_path = c"/lib:/usr/local/lib:/usr/lib".as_ptr();
        }
        STATE.sys_path
    }
}
unsafe fn fill(fd: c_int, out: *mut u8, len: usize) -> bool {
    let mut done = 0;
    while done < len {
        match unsafe { __velc_read_plain(fd, out.add(done).cast(), len - done) } {
            0 => return true,
            n if n > 0 => done += n as usize,
            _ if errno() == EINTR => {}
            _ => return false,
        }
    }
    true
}

/// Names that always mean this library, whatever the search path holds.
const RESERVED: [&[u8]; 7] = [
    b"c.",
    b"pthread.",
    b"rt.",
    b"m.",
    b"dl.",
    b"util.",
    b"xnet.",
];

pub(crate) unsafe fn library(name: *const c_char, needed_by: *mut Dso) -> *mut Dso {
    const NONE: *mut Dso = ptr::null_mut();
    unsafe {
        let bytes = text(name);
        if bytes.is_empty() {
            set_errno(EINVAL);
            return NONE;
        }
        let reserved = bytes
            .strip_prefix(b"lib")
            .and_then(|rest| RESERVED.iter().position(|r| rest.starts_with(r)));
        if let Some(which) = reserved.filter(|_| STATE.listing) {
            static mut SEEN: u32 = 0;
            if SEEN >> which & 1 == 0 {
                SEEN |= 1 << which;
                dprintf(1, c"\t%s => %s (%p)\n".as_ptr(), name, LIBC.name, LIBC.base);
            }
        }
        if reserved.is_some() || same(name, LIBC.name) {
            if LIBC.prev.is_null() {
                append(libc());
            }
            return libc();
        }
        // The library's search for a byte would need its panic handler.
        #[allow(clippy::manual_contains)]
        let explicit = bytes.iter().any(|&c| c == b'/');
        let mut buf = [0u8; 2 * NAME_MAX + 2];
        let (fd, path) = if explicit {
            (__velc_open_plain(name, CLOEXEC, 0), name)
        } else {
            for p in Chain((*STATE.head).next) {
                if !(*p).shortname.is_null() && same((*p).shortname, name) {
                    return p;
                }
            }
            if bytes.len() > NAME_MAX {
                return NONE;
            }
            let mut found = Search::Absent;
            if !STATE.env_path.is_null() {
                found = along(name, STATE.env_path, &mut buf);
            }
            let mut p = needed_by;
            while matches!(found, Search::Absent) && !p.is_null() {
                if !fix_rpath(&mut *p, &mut buf) {
                    found = Search::Inhibit;
                }
                if !(*p).rpath.is_null() {
                    found = along(name, (*p).rpath, &mut buf);
                }
                p = (*p).needed_by;
            }
            if matches!(found, Search::Absent) {
                found = along(name, system_path(), &mut buf);
            }
            (
                if let Search::Open(fd) = found { fd } else { -1 },
                buf.as_ptr().cast(),
            )
        };
        if fd < 0 {
            return NONE;
        }
        let mut st: Stat = core::mem::zeroed();
        if fstat(fd, &raw mut st) < 0 {
            __velc_close_plain(fd);
            return NONE;
        }
        for p in Chain((*STATE.head).next) {
            if (*p).device == st.device && (*p).inode == st.inode {
                if (*p).shortname.is_null() && !explicit {
                    (*p).shortname = after_slash((*p).name);
                }
                __velc_close_plain(fd);
                return p;
            }
        }
        let mut fresh = Dso::EMPTY;
        let mapped = !STATE.no_load && map(fd, &mut fresh).is_some();
        let saved = errno();
        __velc_close_plain(fd);
        set_errno(saved);
        if !mapped {
            return NONE;
        }
        // An absolute path may lead to another C library. Two of them cannot
        // share a process, so this one takes its place.
        fresh.decode();
        let probe = &raw mut fresh;
        let has = |s: &CStr| Query::new(s.as_ptr(), true).one(probe).found();
        if has(c"__libc_start_main") && has(c"stdin") {
            unmap(&fresh);
            return library(c"libc.so".as_ptr(), needed_by);
        }
        let len = strlen(path) + 1;
        let store = zeroed::<u8>(size_of::<Dso>() + len);
        // The module id must not be taken for an object that is then dropped.
        if store.is_null() || (fresh.tls.image != 0 && place_tls(&mut fresh).is_none()) {
            release(store);
            unmap(&fresh);
            set_errno(12);
            return NONE;
        }
        let p = store.cast::<Dso>();
        fresh.device = st.device;
        fresh.inode = st.inode;
        fresh.needed_by = needed_by;
        fresh.name = store.add(size_of::<Dso>()).cast();
        ptr::copy_nonoverlapping(path, fresh.name.cast_mut(), len);
        if !explicit {
            fresh.shortname = after_slash(fresh.name);
        }
        p.write(fresh);
        append(p);
        if STATE.listing {
            dprintf(1, c"\t%s => %s (%p)\n".as_ptr(), name, (*p).name, (*p).base);
        }
        p
    }
}

unsafe extern "C" {
    fn __velc_ld_module(
        id: usize,
        source: usize,
        files: usize,
        memory: usize,
        align: usize,
    ) -> bool;
}

/// Give a new object its TLS module id. Startup modules also receive a
/// place in the static block.
unsafe fn place_tls(d: &mut Dso) -> Option<()> {
    unsafe {
        let t = d.tls;
        if STATE.runtime {
            if !__velc_ld_module(STATE.tls_count + 1, t.image, t.files, t.size, t.align) {
                return None;
            }
        } else {
            let (offset, end) = plan::tls_place(STATE.tls_used, t.image, t.align, t.size)?;
            d.tls.offset = offset;
            STATE.tls_used = end;
            STATE.tls_align = STATE.tls_align.max(t.align);
        }
        STATE.tls_count += 1;
        d.tls_id = STATE.tls_count;
        Some(())
    }
}
pub(crate) unsafe fn place_program_tls(d: &mut Dso) -> bool {
    unsafe { d.tls.size == 0 || place_tls(d).is_some() }
}

pub(crate) unsafe fn append(p: *mut Dso) {
    unsafe {
        (*STATE.tail).next = p;
        (*p).prev = STATE.tail;
        STATE.tail = p;
    }
}

unsafe fn direct(p: *mut Dso) -> Result<(), Stop> {
    static mut BUILTIN: [*mut Dso; 2] = [ptr::null_mut(); 2];
    unsafe {
        if !(*p).deps.is_null() {
            return Ok(());
        }
        // Preloaded objects count as dependencies of the program.
        let first = p == STATE.head;
        let mut count = if first { Chain((*p).next).count() } else { 0 };
        let (dynv, strings) = ((*p).dynv.cast_const(), (*p).strings);
        let needed = || {
            let mut at = dynv;
            core::iter::from_fn(move || {
                loop {
                    let (key, value) = (at.read(), at.add(1).read());
                    if key == 0 {
                        return None;
                    }
                    at = at.add(2);
                    if key == dt::NEEDED {
                        return Some(strings.add(value));
                    }
                }
            })
        };
        count += needed().count();
        let deps: *mut *mut Dso = if first && count < 2 {
            (&raw mut BUILTIN).cast()
        } else {
            zeroed(count + 1)
        };
        if deps.is_null() {
            stop!(c"Error loading dependencies for %s", (*p).name);
            return Ok(());
        }
        (*p).deps = deps;
        let mut n = 0;
        if first {
            for q in Chain((*p).next) {
                deps.add(n).write(q);
                n += 1;
            }
        }
        for name in needed() {
            let dep = library(name, p);
            if dep.is_null() {
                stop!(
                    c"Error loading shared library %s: %m (needed by %s)",
                    name,
                    (*p).name
                );
                continue;
            }
            deps.add(n).write(dep);
            n += 1;
        }
        deps.add(n).write(ptr::null_mut());
        (*p).direct = n;
        Ok(())
    }
}

/// Load the dependencies of `p` and of everything loaded after it.
pub(crate) unsafe fn dependencies(p: *mut Dso) -> Result<(), Stop> {
    unsafe {
        if !(*p).deps.is_null() {
            return Ok(());
        }
        // Objects are appended while this runs, so read `next` afterwards.
        let mut q = p;
        while !q.is_null() {
            direct(q)?;
            q = (*q).next;
        }
    }
    Ok(())
}

/// Extend the direct list of `p` to all dependencies in breadth-first order.
pub(crate) unsafe fn breadth_first(p: *mut Dso) -> Result<(), Stop> {
    unsafe {
        if (*p).bfs_built {
            return Ok(());
        }
        let bound = Chain(STATE.head).count();
        let all = zeroed::<*mut Dso>(bound + 1);
        if all.is_null() {
            stop!(c"Error recording dependencies for %s", (*p).name);
            return Ok(());
        }
        let mut count = 0;
        let take = |from: *mut Dso, count: &mut usize| {
            for i in 0..(*from).direct {
                let dep = (*from).deps.add(i).read();
                if !(*dep).mark && *count < bound {
                    (*dep).mark = true;
                    all.add(*count).write(dep);
                    *count += 1;
                }
            }
        };
        take(p, &mut count);
        let mut i = 0;
        while i < count {
            take(all.add(i).read(), &mut count);
            i += 1;
        }
        for q in Chain(STATE.head) {
            (*q).mark = false;
        }
        (*p).all = all;
        (*p).bfs_built = true;
    }
    Ok(())
}

pub(crate) unsafe fn preload(list: *const c_char) {
    unsafe {
        let separator = |c: &u8| matches!(c, b' ' | b'\t'..=b'\r' | b':');
        for part in text(list).split(separator).filter(|part| !part.is_empty()) {
            let copy = zeroed::<u8>(part.len() + 1);
            if copy.is_null() {
                return;
            }
            ptr::copy_nonoverlapping(part.as_ptr(), copy, part.len());
            library(copy.cast(), ptr::null_mut());
            release(copy);
        }
    }
}
