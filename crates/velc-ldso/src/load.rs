//! Finding, mapping and recording objects and their dependencies.
use super::lookup::{Query, same};
use super::machine;
use super::mapping::{self, HEAD, Mapped, Start, Survey};
use super::object::*;
use super::paths;
use super::plan;
use super::records;
use super::shelf::Shelf;
use super::state::*;
use core::ffi::{CStr, c_char, c_int};
use core::{ptr, slice};

const NAME_MAX: usize = 255;
const PATH_MAX: usize = 4096;
const CLOEXEC: c_int = 0o2000000;
const ENOENT: c_int = 2;
const EACCES: c_int = 13;
const ENOTDIR: c_int = 20;
const EINVAL: c_int = 22;
const ENAMETOOLONG: c_int = 36;

unsafe extern "C" {
    fn __velc_open_plain(path: *const c_char, flags: c_int, mode: u32) -> c_int;
    fn __velc_close_plain(fd: c_int) -> c_int;
    fn munmap(at: usize, len: usize) -> c_int;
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
unsafe fn stack_request(size: usize) {
    const LIMIT: usize = 8 << 20;
    if size == 0 || unsafe { STATE.runtime } {
        return;
    }
    let mut attr = Attr([0; 7]);
    unsafe {
        pthread_getattr_default_np(&raw mut attr);
        if size > attr.0[0] {
            attr.0[0] = size.min(LIMIT);
            pthread_setattr_default_np(&raw const attr);
        }
    }
}

/// Describe an object that the kernel mapped.
pub(crate) unsafe fn kernel_mapped(d: *mut Dso) {
    unsafe {
        let d = &mut *d;
        let s = mapping::survey_image(Dso::headers(d), STATE.page);
        if s.dynamic != 0 {
            d.dynv = d.at(s.dynamic);
        }
        d.relro = s.relro;
        stack_request(s.stack);
        let low = plan::floor(s.low, STATE.page);
        let high = plan::ceil(s.high, STATE.page).unwrap_or(low);
        d.map = d.base.wrapping_add(low);
        d.map_len = high.wrapping_sub(low);
        d.kernel_mapped = true;
    }
}

pub(crate) unsafe fn unmap(d: *mut Dso) {
    unsafe {
        machine::forget(d);
        if (*d).map != 0 && (*d).map_len != 0 {
            munmap((*d).map, (*d).map_len);
        }
    }
}

/// Map the file into fresh address space. On failure errno tells why, and
/// nothing stays mapped. Returns the run-time addresses of the entry point and of the
/// path of the interpreter, as `Mapped` has it.
pub(crate) unsafe fn map(fd: c_int, d: &mut Dso) -> Option<(usize, usize)> {
    let mut survey = Survey::NONE;
    let mut separate = ptr::null_mut();
    unsafe {
        let done = map_with(fd, &mut survey, &mut separate, &mut d.spans);
        release(separate);
        stack_request(survey.stack);
        let (start, mapped) = match done {
            Ok(done) => done,
            Err(code) => {
                machine::forget(d);
                set_errno(code);
                return None;
            }
        };
        d.map = mapped.at;
        d.map_len = mapped.len;
        d.base = mapped.base;
        d.relro = survey.relro;
        if mapped.phdr != 0 {
            d.phdr = ptr::with_exposed_provenance(mapped.phdr);
            d.phnum = start.header.phnum as usize;
            d.phentsize = start.header.phentsize as usize;
        }
        d.dynv = ptr::with_exposed_provenance_mut(mapped.dynv);
        d.tls.files = survey.tls_files;
        d.tls.size = survey.tls_size;
        d.tls.align = survey.tls_align;
        if d.tls.size != 0 {
            d.tls.image = d.base.wrapping_add(survey.tls);
        }
        Some((
            d.base.wrapping_add(start.header.entry),
            mapped.interpreter,
        ))
    }
}
unsafe fn map_with(
    fd: c_int,
    survey: &mut Survey,
    separate: &mut *mut u8,
    spans: &mut machine::Spans,
) -> Result<(Start, Mapped), c_int> {
    let mut buf = [0; HEAD];
    let start = mapping::start(fd, &mut buf)?;
    let size = start.table_size();
    let mut table = None;
    if size > HEAD - size_of::<Ehdr>() {
        unsafe {
            *separate = zeroed(size);
            if separate.is_null() {
                return Err(errno());
            }
            // SAFETY: it has this size, and only this function uses it.
            table = Some(slice::from_raw_parts_mut(*separate, size));
        }
    }
    // SAFETY: `STATE.page` is AT_PAGESZ. `__velc_ld_symbols` takes it from the
    // auxiliary vector before any file is mapped, and nobody changes it later.
    let mapped = unsafe { mapping::map(fd, &start, &mut buf, table, STATE.page, survey, spans) }?;
    Ok((start, mapped))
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
/// The allocator may be the one of the program, so `d` is not borrowed.
unsafe fn fix_rpath(d: *mut Dso, buf: &mut [u8; 2 * NAME_MAX + 2]) -> bool {
    unsafe {
        if !(*d).rpath.is_null() || (*d).rpath_orig.is_null() {
            return true;
        }
        let raw = text((*d).rpath_orig);
        let Some(tokens) = paths::tokens(raw) else {
            return true;
        };
        if tokens == 0 {
            (*d).rpath = (*d).rpath_orig;
            return true;
        }
        if tokens > isize::MAX as usize / PATH_MAX {
            return true;
        }
        let origin = if (*d).kernel_mapped {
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
            text((*d).name)
        };
        if STATE.secure && origin.first() != Some(&b'/') {
            return true;
        }
        // A program started through the interpreter may have a bare name.
        let origin = match paths::last_slash(origin) {
            Some(at) => origin.get(..at).unwrap_or(&[]),
            None => b".",
        };
        // The strings are in memory, so only their product can be too large.
        let size = tokens.saturating_mul(origin.len());
        let mut out = Shelf::<u8>::fresh(size.saturating_add(raw.len() + 1));
        let done = paths::expand(raw, origin, &mut out);
        let out = out.take();
        if !done {
            release(out);
            return false;
        }
        (*d).rpath = out.cast();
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
        // An interpreter in "/lib" makes the prefix empty, and one in
        // "/opt/lib" makes it "/opt".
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
            machine::PATH_FILE.as_ptr(),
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
            let store = zeroed::<u8>(size.saturating_add(1));
            STATE.sys_path = store.cast();
            if store.is_null() || !mapping::contents(fd, slice::from_raw_parts_mut(store, size)) {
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
                if !fix_rpath(p, &mut buf) {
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
            unmap(&raw mut fresh);
            return library(c"libc.so".as_ptr(), needed_by);
        }
        let len = strlen(path) + 1;
        let store = zeroed::<u8>(size_of::<Dso>() + len);
        // The module id must not be taken for an object that is then dropped.
        if store.is_null() || (fresh.tls.image != 0 && place_tls(&mut fresh).is_none()) {
            release(store);
            unmap(&raw mut fresh);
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
            let (offset, end) = machine::tls_place(STATE.tls_used, t.image, t.align, t.size)?;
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
        if (*p).deps.made() {
            return Ok(());
        }
        // Preloaded objects count as dependencies of the program.
        let first = p == STATE.head;
        let mut count = if first { Chain((*p).next).count() } else { 0 };
        count += records::count(Pairs::new((*p).dynv), dt::NEEDED);
        (*p).deps = if first && count < 2 {
            Shelf::over((&raw mut BUILTIN).cast(), 2)
        } else {
            Shelf::fresh(count + 1)
        };
        if !(*p).deps.made() {
            stop!(c"Error loading dependencies for %s", (*p).name);
            return Ok(());
        }
        if first {
            for q in Chain((*p).next) {
                (*p).deps.push(q);
            }
        }
        let mut tags = Pairs::new((*p).dynv);
        while let Some((key, value)) = tags.next() {
            if key != dt::NEEDED {
                continue;
            }
            let name = (*p).tables.string(value);
            let dep = library(name, p);
            if dep.is_null() {
                stop!(
                    c"Error loading shared library %s: %m (needed by %s)",
                    name,
                    (*p).name
                );
                continue;
            }
            (*p).deps.push(dep);
        }
        Ok(())
    }
}

/// Load the dependencies of `p` and of everything loaded after it.
pub(crate) unsafe fn dependencies(p: *mut Dso) -> Result<(), Stop> {
    unsafe {
        if (*p).deps.made() {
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
        // Every object is listed at most once.
        let mut all = Shelf::fresh(Chain(STATE.head).count() + 1);
        if !all.made() {
            stop!(c"Error recording dependencies for %s", (*p).name);
            return Ok(());
        }
        let mut next = Some(p);
        let mut i = 0;
        while let Some(from) = next {
            let mut k = 0;
            while let Some(dep) = (*from).deps.item(k) {
                if !(*dep).mark && all.push(dep) {
                    (*dep).mark = true;
                }
                k += 1;
            }
            next = all.item(i);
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
            let mut copy = Shelf::<u8>::fresh(part.len() + 1);
            let done = copy.extend(part) && copy.push(0);
            let copy = copy.take();
            if done {
                library(copy.cast(), ptr::null_mut());
            }
            release(copy);
            if !done {
                return;
            }
        }
    }
}
