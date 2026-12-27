//! Mapping of a file that nobody has checked.
//!
//! Every number of the file is taken as it is. Verus proves that the headers
//! are read inside the buffer, and that no replaced page, no byte that is
//! cleared and no word of the dynamic section lies outside the address range
//! that the kernel gave for this file.
use super::files::__velc_open_plain;
use super::machine;
use super::paths::Path;
use super::plan::{ceil, floor};
#[cfg(verus_keep_ghost)]
use super::records::headers_fit;
use super::records::{HEADER, Headers, Phdr, Table};
use super::state::errno;
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
use vstd::prelude::*;

unsafe extern "C" {
    fn __velc_read_plain(fd: c_int, buf: *mut c_void, len: usize) -> isize;
    fn pread(fd: c_int, buf: *mut c_void, len: usize, offset: i64) -> isize;
    fn mmap(at: usize, len: usize, prot: c_int, flags: c_int, fd: c_int, offset: i64) -> usize;
    fn munmap(at: usize, len: usize) -> c_int;
    #[allow(clashing_extern_declarations)] // The words of the record.
    fn fstat(fd: c_int, out: *mut [u64; 18]) -> c_int;
    fn mprotect(at: usize, len: usize, prot: c_int) -> c_int;
    fn readlink(path: *const c_char, out: *mut c_char, len: usize) -> isize;
}

verus! {

const PRIVATE: i32 = 2;
const FIXED: i32 = 0x10;
const ANONYMOUS: i32 = 0x20;

pub const PT_LOAD: u32 = 1;
pub const PT_DYNAMIC: u32 = 2;
pub const PT_INTERP: u32 = 3;
pub const PT_TLS: u32 = 7;
pub const PT_GNU_STACK: u32 = 0x6474_e551;
pub const PT_GNU_RELRO: u32 = 0x6474_e552;
const TEXTREL: usize = 22;
const CLOEXEC: i32 = 0o2000000;
const EINTR: i32 = 4;
const ENOEXEC: i32 = 8;
const ENOMEM: i32 = 12;
const EBUSY: i32 = 16;
const EINVAL: i32 = 22;
const ENOSYS: i32 = 38;

/// Bytes of the first read, and of the file header in it.
pub const HEAD: usize = 960;
const FILE: usize = 64;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Ehdr {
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

impl Ehdr {
    pub open spec fn written(self, b: Seq<u8>) -> bool {
        &&& self.kind == short_of(b, 16) && self.machine == short_of(b, 18) && self.version == half_of(b, 20)
        &&& self.entry == word_of(b, 24) && self.phoff == word_of(b, 32) && self.shoff == word_of(b, 40)
        &&& self.flags == half_of(b, 48) && self.ehsize == short_of(b, 52)
        &&& self.phentsize == short_of(b, 54) && self.phnum == short_of(b, 56)
    }
}

/// The start of a file: `got` bytes, the last of `HEAD` are zero if it is short.
pub struct Start {
    pub header: Ehdr,
    pub got: usize,
}

impl Start {
    pub open spec fn table(self) -> int {
        self.header.phentsize * self.header.phnum
    }

    #[inline]
    pub fn table_size(&self) -> (r: usize)
        ensures r == self.table(),
    {
        let (step, count) = (self.header.phentsize as usize, self.header.phnum as usize);
        assert(step * count <= 0xffff * 0xffff) by (nonlinear_arith) requires step <= 0xffff, count <= 0xffff;
        step * count
    }
}

/// What the headers of a file say about it as a whole.
#[derive(Clone, Copy)]
pub struct Survey {
    pub low: usize,
    pub high: usize,
    pub flags: u32,
    pub offset: usize,
    pub loads: bool,
    pub dynamic: usize,
    pub tls: usize,
    pub tls_files: usize,
    pub tls_size: usize,
    pub tls_align: usize,
    pub relro: (usize, usize),
    /// The largest stack that is asked for.
    pub stack: usize,
    /// The path of the interpreter, or zero.
    pub interpreter: usize,
}

impl Survey {
    pub const NONE: Survey = Survey {
        low: usize::MAX, high: 0, flags: 0, offset: 0, loads: false, dynamic: 0,
        tls: 0, tls_files: 0, tls_size: 0, tls_align: 0, relro: (0, 0), stack: 0, interpreter: 0,
    };

    fn note(&mut self, p: &Phdr, page: usize) {
        match p.kind {
            PT_DYNAMIC => { self.dynamic = p.vaddr; },
            PT_INTERP => { self.interpreter = p.vaddr; },
            PT_TLS => {
                self.tls = p.vaddr;
                self.tls_align = p.align;
                self.tls_files = p.filesz;
                self.tls_size = p.memsz;
            },
            PT_GNU_RELRO => {
                self.relro = (floor(p.vaddr, page), floor(p.vaddr.wrapping_add(p.memsz), page));
            },
            PT_GNU_STACK => { if p.memsz > self.stack { self.stack = p.memsz; } },
            PT_LOAD => {
                if p.vaddr < self.low {
                    self.low = p.vaddr;
                    self.flags = p.flags;
                    self.offset = p.offset;
                    self.loads = true;
                }
                let end = p.vaddr.wrapping_add(p.memsz);
                if end > self.high { self.high = end; }
            },
            _ => {},
        }
    }
}

/// What the headers of a file say.
fn survey(table: &Table, page: usize) -> Survey {
    let mut s = Survey::NONE;
    let mut i: usize = 0;
    while i < table.len()
        decreases table.list().len() - i,
    {
        s.note(&table.header(i), page);
        i += 1;
    }
    s
}

/// What these headers in memory say.
pub fn survey_image(mut headers: Headers, page: usize) -> Survey {
    let mut s = Survey::NONE;
    while let Some(p) = headers.next()
        decreases headers.rest(),
    {
        s.note(&p, page);
    }
    s
}

/// An address range that the kernel gave to this load and to nobody else.
#[verifier::external_body]
pub tracked struct Space {}

impl Space {
    pub uninterp spec fn at(self) -> int;

    pub uninterp spec fn len(self) -> int;

    /// The size of the pages that the kernel replaces.
    pub uninterp spec fn page(self) -> int;

    pub open spec fn has(self, at: int, n: int) -> bool {
        self.at() <= at && 0 <= n && at + n <= self.at() + self.len()
    }

    /// Whole pages of the range.
    pub open spec fn pages(self, at: int, n: int) -> bool {
        self.has(at, n) && n > 0 && at % self.page() == 0 && n % self.page() == 0
    }
}

/// Where an object is in memory, and the right to unmap it if this linker mapped it.
#[allow(dead_code)] // The ghost field.
pub struct Range {
    at: usize,
    len: usize,
    own: bool,
    space: Tracked<Option<Space>>,
}

/// The address and the length. A method would be in the object of the verifier only,
/// because a static has a `Range`.
pub closed spec fn extent(r: Range) -> (int, int) {
    (r.at as int, r.len as int)
}

impl Range {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.own ==> (self.space@ matches Some(s) && s.at() == self.at && s.len() == self.len)
    }

    /// No range.
    pub const fn none() -> (r: Self)
        ensures extent(r) == (0int, 0int),
    {
        Self::foreign(0, 0)
    }

    /// The range of an object that the kernel mapped before this linker ran. It is
    /// never unmapped.
    pub const fn foreign(at: usize, len: usize) -> (r: Self)
        ensures extent(r) == (at as int, len as int),
    {
        Self { at, len, own: false, space: Tracked(None) }
    }

    #[inline(always)]
    pub fn at(&self) -> (r: usize)
        ensures r == extent(*self).0,
    {
        self.at
    }

    #[inline(always)]
    pub fn len(&self) -> (r: usize)
        ensures r == extent(*self).1,
    {
        self.len
    }

    /// Unmap the file, if this linker mapped it, and forget the range.
    ///
    /// # Safety
    /// Nobody uses an address in the range any more.
    #[inline(always)] // Its symbol would have another number in the object of the verifier.
    pub unsafe fn give_back(&mut self)
        ensures extent(*final(self)) == (0int, 0int),
    {
        let mut now = Self::none();
        core::mem::swap(self, &mut now);
        proof { use_type_invariant(&now); }
        if now.own { unmap(now.at, now.len, Tracked(now.space.get().tracked_unwrap())); }
    }
}

/// A file in memory.
pub struct Mapped {
    #[allow(dead_code)] // Only a check of the file asks for it.
    pub at: usize,
    #[allow(dead_code)] // As above.
    pub len: usize,
    pub base: usize,
    /// The program headers, if a segment has them.
    pub phdr: usize,
    pub dynv: usize,
    /// All of it can be written, because relocations change the code.
    #[allow(dead_code)] // Only a check of the file asks for it.
    pub opened: bool,
    /// The path of the interpreter: zero if there is none, and `NOWHERE` if it is
    /// not a string of a segment.
    pub interpreter: usize,
}

pub const NOWHERE: usize = usize::MAX;

impl Mapped {
    /// What the linker reads later is in the range of the file: the start of
    /// the dynamic section, the program headers if there are any, and the
    /// template of the thread-local data.
    pub open spec fn holds(self, header: Ehdr, s: Survey) -> bool {
        let end = self.at + self.len;
        let template = self.base.wrapping_add(s.tls);
        &&& end <= usize::MAX
        &&& self.at <= self.dynv && self.dynv + 8 <= end
        &&& self.phdr != 0 ==> self.at <= self.phdr
            && headers_fit(self.phdr as int, header.phnum as int, header.phentsize as int, end)
        &&& s.tls_size != 0 && s.tls_files != 0 ==> self.at <= template && template + s.tls_files <= end
            && s.tls_files <= s.tls_size
    }
}

/// PF_X, PF_W, PF_R to PROT_READ, PROT_WRITE, PROT_EXEC.
fn protection(flags: u32) -> (r: i32)
    ensures 0 <= r < 8, (r & 2 != 0) == (flags & 2 != 0),
{
    let r = (flags >> 2 & 1) | (flags & 2) | (flags & 1) << 2;
    assert(r < 8 && (r as i32 & 2 != 0) == (flags & 2 != 0)) by (bit_vector)
        requires r == (flags >> 2 & 1) | (flags & 2) | (flags & 1) << 2;
    r as i32
}

/// The parts of a segment, as distances from the lowest page of the file.
struct Segment {
    /// Whole pages: the segment with the pages it only touches.
    at: usize,
    len: usize,
    /// Bytes of its last file page that have to be zero.
    zero: usize,
    zeros: usize,
    /// Pages behind the file.
    more: usize,
    extra: usize,
}

impl Segment {
    spec fn valid(self, room: int, page: int) -> bool {
        &&& self.at + self.len <= room && self.at as int % page == 0 && self.len as int % page == 0
        &&& self.at <= self.zero && self.zero + self.zeros <= self.at + self.len && self.zeros < page
        &&& self.at <= self.more && self.more + self.extra <= self.at + self.len
        &&& self.more as int % page == 0 && self.extra as int % page == 0
    }
}

proof fn difference(a: int, b: int, page: int)
    requires page > 0, a % page == 0, b % page == 0,
    ensures (a - b) % page == 0, (a + b) % page == 0,
{
    vstd::arithmetic::div_mod::lemma_sub_mod_noop(a, b, page);
    vstd::arithmetic::div_mod::lemma_add_mod_noop(a, b, page);
    assert(0int % page == 0) by (nonlinear_arith) requires page > 0;
}

/// Between two multiples of a page is at least one page.
proof fn apart(a: int, b: int, page: int)
    requires page > 0, a % page == 0, b % page == 0, a < b,
    ensures a + page <= b,
{
    let (p, q) = (a / page, b / page);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(a, page);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(b, page);
    assert(p < q) by (nonlinear_arith) requires page * p < page * q, page > 0;
    assert(page * (p + 1) <= page * q) by (nonlinear_arith) requires p + 1 <= q, page > 0;
    assert(page * (p + 1) == page * p + page) by (nonlinear_arith);
}

/// Where a segment goes. None if it does not fit between the ends of the
/// range, which is so only if its addresses overflow.
fn segment(p: &Phdr, low: usize, room: usize, page: usize) -> (r: Option<Segment>)
    requires page > 0, low as int % page as int == 0,
    ensures r matches Some(s) ==> {
        &&& s.valid(room as int, page as int)
        &&& s.at <= p.vaddr - low && p.vaddr - low + p.memsz <= s.at + s.len
        // What the file does not fill is cleared or comes from new pages.
        &&& p.memsz > p.filesz && p.flags & 2 != 0 ==> s.zero == p.vaddr - low + p.filesz
            && s.more == s.zero + s.zeros && (s.extra > 0 || p.vaddr - low + p.memsz <= s.more)
            && (s.extra > 0 ==> s.more + s.extra == s.at + s.len)
        &&& !(p.memsz > p.filesz && p.flags & 2 != 0) ==> s.zeros == 0 && s.extra == 0
    },
{
    if p.vaddr < low || p.memsz > usize::MAX - p.vaddr { return None; }
    let start = floor(p.vaddr, page);
    let stop = ceil(p.vaddr + p.memsz, page)?;
    proof {
        // Both are multiples of the page, and the segment starts above `low`.
        let (a, b, d) = (start as int, low as int, page as int);
        if a < b { apart(a, b, d); }
        difference(a, b, d);
        difference(stop as int, a, d);
        difference(a, a, d);
    }
    let (at, len) = (start - low, stop - start);
    if at > room || len > room - at { return None; }
    if p.memsz <= p.filesz || p.flags & 2 == 0 {
        return Some(Segment { at, len, zero: at, zeros: 0, more: at, extra: 0 });
    }
    let data = p.vaddr + p.filesz;
    let whole = ceil(data, page)?;
    proof {
        let d = page as int;
        if stop < whole { apart(stop as int, whole as int, d); }
        difference(whole as int, low as int, d);
        difference(stop as int, whole as int, d);
    }
    Some(Segment { at, len, zero: data - low, zeros: whole - data, more: whole - low, extra: stop - whole })
}

/// Read the start of a file. An error is a number of the C library.
pub fn start(fd: i32, buf: &mut [u8; HEAD]) -> (r: Result<Start, i32>)
    ensures r matches Ok(s) ==> s.header.written(final(buf)@),
{
    let got = read_head(fd, buf);
    if got < 0 { return Err(last_error()); }
    let header = file_header(buf);
    if (got as usize) < FILE || (header.kind != 3 && header.kind != 2) { return Err(ENOEXEC); }
    Ok(Start { header, got: got as usize })
}

/// Whether the file has the last byte of the program headers. Two numbers of a
/// damaged file can ask for gigabytes, so this comes before any memory for them.
/// The errors are those of a read of all headers.
pub fn has_table(fd: i32, start: &Start) -> (r: Result<(), i32>) {
    let size = start.table_size();
    if size == 0 { return Ok(()); }
    let Some(last) = start.header.phoff.checked_add(size - 1) else { return Err(EINVAL); };
    let mut byte = [0u8; 1];
    let n = read_at(fd, &mut byte, 0, 1, last);
    if n < 0 { return Err(last_error()); }
    if n == 0 { return Err(ENOEXEC); }
    Ok(())
}

/// Map a file. `separate` has the size of the program headers if `buf` has no
/// room for them.
/// After an error nothing stays mapped, but `spans` may have cells.
///
/// # Safety
/// `page` is the page size of the kernel, as AT_PAGESZ gives it, or zero, which
/// is refused. The proof that no page outside the range is replaced starts
/// from it, and nothing here can check it.
pub unsafe fn map(fd: i32, start: &Start, buf: &mut [u8; HEAD], separate: Option<&mut [u8]>, page: usize, s: &mut Survey,
    spans: &mut machine::Spans) -> (r: Result<(Mapped, Range), i32>)
    requires page != 0 ==> kernel_page(page as int),
    ensures r matches Ok(m) ==> m.0.holds(start.header, *final(s)) && extent(m.1) == (m.0.at as int, m.0.len as int),
{
    let size = start.table_size();
    let phoff = start.header.phoff;
    if size > HEAD - FILE {
        let Some(table) = separate else { return Err(ENOEXEC); };
        if table.len() != size { return Err(ENOEXEC); }
        let n = read_at(fd, table, 0, size, phoff);
        if n < 0 { return Err(last_error()); }
        if n as usize != size { return Err(ENOEXEC); }
        return unsafe { place(fd, start, table, 0, page, s, spans) };
    }
    if phoff <= start.got && size <= start.got - phoff { return unsafe { place(fd, start, buf, phoff, page, s, spans) }; }
    let n = read_at(fd, buf, FILE, size, phoff);
    if n < 0 { return Err(last_error()); }
    if n as usize != size { return Err(ENOEXEC); }
    unsafe { place(fd, start, buf, FILE, page, s, spans) }
}

/// # Safety
/// As for `map`.
#[allow(clippy::absurd_extreme_comparisons)] // LARGEST may be every address.
unsafe fn place(fd: i32, start: &Start, bytes: &[u8], from: usize, page: usize, s: &mut Survey,
    spans: &mut machine::Spans) -> (r: Result<(Mapped, Range), i32>)
    requires page != 0 ==> kernel_page(page as int),
    ensures r matches Ok(m) ==> m.0.holds(start.header, *final(s)) && extent(m.1) == (m.0.at as int, m.0.len as int),
{
    let (count, step) = (start.header.phnum as usize, start.header.phentsize as usize);
    let Some(headers) = Table::new(bytes, from, count, step) else { return Err(ENOEXEC); };
    *s = survey(&headers, page);
    if !s.loads || s.dynamic == 0 || page == 0 { return Err(ENOEXEC); }
    let low = floor(s.low, page);
    let Some(high) = ceil(s.high, page) else { return Err(ENOEXEC); };
    // Reserve the whole range with the first segment's file mapping. The part
    // past the end of the file is replaced or never touched.
    let offset = floor(s.offset, page);
    let len = high.wrapping_sub(low).wrapping_add(offset);
    // No kernel has so much address space for a process.
    if len > machine::LARGEST { return Err(ENOMEM); }
    let Some(size) = machine::mappable(fd, &headers, page) else { return Err(ENOEXEC); };
    let (at, space) = unsafe { reserve(low, len, protection(s.flags), fd, offset, Ghost(page as int)) };
    if at == usize::MAX { return Err(last_error()); }
    let done = if start.header.kind != 3 && low != 0 && at != low {
        Err(EBUSY)
    } else {
        match fill(fd, start, &headers, page, s, low, at, len, Tracked(space.borrow())) {
            Ok(m) => match unsafe { machine::admits(&headers, size, page, &m, s, spans) } {
                Some(true) => Ok(m),
                Some(false) => Ok(Mapped { interpreter: NOWHERE, ..m }),
                None => Err(ENOEXEC),
            },
            Err(code) => Err(code),
        }
    };
    match done {
        Ok(m) => Ok((m, Range { at, len, own: true, space: Tracked(Some(space.get())) })),
        Err(code) => {
            unmap(at, len, space);
            Err(code)
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn fill(fd: i32, start: &Start, headers: &Table, page: usize, s: &Survey, low: usize, at: usize, len: usize,
    Tracked(space): Tracked<&Space>) -> (r: Result<Mapped, i32>)
    requires
        page > 0, low as int % page as int == 0, at as int % page as int == 0, at + len <= usize::MAX,
        space.at() == at, space.len() == len, space.page() == page,
    ensures r matches Ok(m) ==> m.holds(start.header, *s) && m.at == at && m.len == len,
{
    let (count, step, phoff) = (start.header.phnum as usize, start.header.phentsize as usize, start.header.phoff);
    let size = start.table_size();
    let base = at.wrapping_sub(low);
    let mut phdr: usize = 0;
    let mut i: usize = 0;
    while i < headers.len()
        invariant
            page > 0, low as int % page as int == 0, at as int % page as int == 0, at + len <= usize::MAX,
            space.at() == at, space.len() == len, space.page() == page,
            phdr != 0 ==> at <= phdr && headers_fit(phdr as int, count as int, step as int, at + len),
        decreases headers.list().len() - i,
    {
        let p = headers.header(i);
        i += 1;
        if p.kind != PT_LOAD { continue; }
        if phdr == 0 && phoff >= p.offset && phoff.wrapping_add(size) <= p.offset.wrapping_add(p.filesz) {
            phdr = table(at, len, p.vaddr.wrapping_sub(low).wrapping_add(phoff - p.offset), count, step);
        }
        let Some(part) = segment(&p, low, len, page) else { return Err(ENOEXEC); };
        let prot = protection(p.flags);
        proof {
            difference(at as int, part.at as int, page as int);
            difference(at as int, part.more as int, page as int);
        }
        // The lowest segment is already mapped.
        let offset = floor(p.offset, page);
        if part.at != 0 && part.len != 0
            && !unsafe { replace(at + part.at, part.len, prot, PRIVATE | FIXED, fd, offset, Tracked(space)) }
        {
            return Err(last_error());
        }
        if part.zeros != 0 { unsafe { clear(at + part.zero, part.zeros, Tracked(space)) }; }
        if part.extra != 0
            && !unsafe { replace(at + part.more, part.extra, prot, PRIVATE | FIXED | ANONYMOUS, -1, 0, Tracked(space)) }
        {
            return Err(last_error());
        }
    }
    let there = s.dynamic.wrapping_sub(low);
    let Some(room) = machine::reach(headers, s.dynamic, low, len) else { return Err(ENOEXEC); };
    let Some(textrel) = dynamic(at, room, there, Tracked(space)) else { return Err(ENOEXEC); };
    let opened = textrel && unsafe { open_up(at, len, Tracked(space)) };
    if textrel && !opened {
        let code = last_error();
        if code != ENOSYS { return Err(code); }
    }
    // The template of the thread-local data is copied from here. One without
    // bytes can lie behind the last segment.
    if s.tls_size != 0 && s.tls_files != 0
        && (s.tls_files > s.tls_size || !inside(s.tls.wrapping_sub(low), s.tls_files, len))
    {
        return Err(ENOEXEC);
    }
    let interpreter = if s.interpreter == 0 { 0 } else { base.wrapping_add(s.interpreter) };
    Ok(Mapped { at, len, base, phdr, dynv: base.wrapping_add(s.dynamic), opened, interpreter })
}

fn inside(at: usize, n: usize, len: usize) -> (r: bool)
    ensures r <==> at + n <= len,
{
    at <= len && n <= len - at
}

/// The address of the program headers, or zero if they are not all there.
fn table(at: usize, len: usize, there: usize, count: usize, step: usize) -> (r: usize)
    requires at + len <= usize::MAX,
    ensures r != 0 ==> r == at + there && headers_fit(r as int, count as int, step as int, at + len),
{
    if count == 0 || step > 0xffff || count > 0xffff { return 0; }
    assert((count - 1) * step <= 0xffff * 0xffff) by (nonlinear_arith) requires 1 <= count <= 0xffff, 0 <= step <= 0xffff;
    assert(0 <= (count - 1) * step) by (nonlinear_arith) requires 1 <= count, 0 <= step;
    if inside(there, (count - 1) * step + HEADER, len) { at + there } else { 0 }
}

/// Whether the dynamic section has a TEXTREL entry. None if the section does
/// not end inside the file's range.
fn dynamic(at: usize, len: usize, there: usize, Tracked(space): Tracked<&Space>) -> (r: Option<bool>)
    requires at + len <= usize::MAX, space.at() == at, len <= space.len(),
    ensures r is Some ==> there + 8 <= len,
{
    let mut i = there;
    let mut found = false;
    while inside(i, 8, len)
        invariant
            at + len <= usize::MAX, space.at() == at, len <= space.len(), there <= i,
        decreases len - i,
    {
        let key = unsafe { word(at + i, Tracked(space)) };
        if key == 0 { return Some(found); }
        if key == TEXTREL { found = true; }
        if !inside(i, 16, len) { return None; }
        i += 16;
    }
    None
}

/// Read a file into `out` until one of them ends. False if it cannot be read.
#[verifier::exec_allows_no_decreases_clause]
pub fn contents(fd: i32, out: &mut [u8]) -> bool {
    let mut done: usize = 0;
    while done < out.len()
        invariant done <= out.len(),
    {
        let n = read_on(fd, out, done);
        if n == 0 { return true; }
        if n > 0 { done += n as usize; } else if last_error() != EINTR { return false; }
    }
    true
}

/// The error number of the last call.
#[verifier::external_body]
fn last_error() -> i32 {
    errno()
}

/// `read`, which stores at most what the buffer has room for.
#[verifier::external_body]
fn read_head(fd: i32, buf: &mut [u8; HEAD]) -> (r: isize)
    ensures r <= HEAD,
{
    // SAFETY: the buffer is borrowed, and any byte is a value of it.
    unsafe { __velc_read_plain(fd, buf.as_mut_ptr().cast(), HEAD) }
}

/// `read` into the bytes from byte `from` on.
#[verifier::external_body]
fn read_on(fd: i32, buf: &mut [u8], from: usize) -> (r: isize)
    requires from <= old(buf)@.len(),
    ensures final(buf)@.len() == old(buf)@.len(), from + r <= final(buf)@.len(),
{
    // SAFETY: the bytes are borrowed, and the precondition.
    unsafe { __velc_read_plain(fd, buf.as_mut_ptr().add(from).cast(), buf.len() - from) }
}

/// `pread` into `n` bytes from byte `from` on. The kernel sees the place in the
/// file as a signed number.
#[verifier::external_body]
fn read_at(fd: i32, buf: &mut [u8], from: usize, n: usize, place: usize) -> (r: isize)
    requires from + n <= old(buf)@.len(),
    ensures final(buf)@.len() == old(buf)@.len(), r <= n,
{
    // SAFETY: the bytes are borrowed, and the precondition.
    unsafe { pread(fd, buf.as_mut_ptr().add(from).cast(), n, place as i64) }
}

/// The size of a file.
#[verifier::external_body]
pub fn file_size(fd: i32) -> Option<usize> {
    let mut stat = [0u64; 18];
    // SAFETY: the kernel's record has 144 or 128 bytes, and the size is the seventh word.
    if unsafe { fstat(fd, &raw mut stat) } != 0 { None } else { Some(stat[6] as usize) }
}

/// Open a file to read it. An error is below zero.
#[verifier::external_body]
pub fn open(path: &Path) -> i32 {
    // SAFETY: the type says that a zero byte ends the path.
    unsafe { __velc_open_plain(path.bytes().as_ptr().cast(), CLOEXEC, 0) }
}

/// Store the path of the program, without a zero byte. An error is below zero.
#[verifier::external_body]
pub fn program_path(out: &mut [u8]) -> (r: isize)
    ensures final(out)@.len() == old(out)@.len(), r <= final(out)@.len(),
{
    // SAFETY: the bytes are borrowed.
    unsafe { readlink(c"/proc/self/exe".as_ptr(), out.as_mut_ptr().cast(), out.len()) }
}

/// The little-endian numbers at byte `i` of a file.
pub open spec fn short_of(b: Seq<u8>, i: int) -> u16 {
    (b[i] as u16) | (b[i + 1] as u16) << 8
}

pub open spec fn half_of(b: Seq<u8>, i: int) -> u32 {
    (short_of(b, i) as u32) | (short_of(b, i + 2) as u32) << 16
}

pub open spec fn word_of(b: Seq<u8>, i: int) -> usize {
    (half_of(b, i) as usize) | (half_of(b, i + 4) as usize) << 32
}

#[inline(always)]
fn short(b: &[u8; HEAD], i: usize) -> (r: u16)
    requires i + 2 <= HEAD,
    ensures r == short_of(b@, i as int),
{
    (b[i] as u16) | (b[i + 1] as u16) << 8
}

#[inline(always)]
fn half(b: &[u8; HEAD], i: usize) -> (r: u32)
    requires i + 4 <= HEAD,
    ensures r == half_of(b@, i as int),
{
    (short(b, i) as u32) | (short(b, i + 2) as u32) << 16
}

#[inline(always)]
fn long(b: &[u8; HEAD], i: usize) -> (r: usize)
    requires i + 8 <= HEAD,
    ensures r == word_of(b@, i as int),
{
    (half(b, i) as usize) | (half(b, i + 4) as usize) << 32
}

/// The numbers of the header, from the places that the ELF format gives them.
#[inline(always)]
fn file_header(b: &[u8; HEAD]) -> (r: Ehdr)
    ensures r.written(b@),
{
    Ehdr {
        ident: [b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        kind: short(b, 16),
        machine: short(b, 18),
        version: half(b, 20),
        entry: long(b, 24),
        phoff: long(b, 32),
        shoff: long(b, 40),
        flags: half(b, 48),
        ehsize: short(b, 52),
        phentsize: short(b, 54),
        phnum: short(b, 56),
        rest: [short(b, 58), short(b, 60), short(b, 62)],
    }
}

/// The kernel maps whole pages of this size: it is AT_PAGESZ.
pub uninterp spec fn kernel_page(n: int) -> bool;

/// `mmap` without `MAP_FIXED`: the kernel takes a range that nobody uses.
///
/// # Safety
/// The precondition. The range starts at a multiple of the page size.
#[verifier::external_body]
unsafe fn reserve(low: usize, len: usize, prot: i32, fd: i32, offset: usize, Ghost(page): Ghost<int>)
    -> (r: (usize, Tracked<Space>))
    requires kernel_page(page),
    ensures r.0 != usize::MAX ==> {
        &&& r.0 + len <= usize::MAX && r.0 as int % page == 0
        &&& r.1@.at() == r.0 && r.1@.len() == len && r.1@.page() == page
    },
{
    // SAFETY: a mapping at a free place changes no memory that is in use.
    (unsafe { mmap(low, len, prot, PRIVATE, fd, offset as i64) }, Tracked::assume_new())
}

/// `mmap` over pages of the range.
///
/// # Safety
/// The precondition: these are pages of this load. No reference to them exists.
#[verifier::external_body]
unsafe fn replace(at: usize, n: usize, prot: i32, flags: i32, fd: i32, offset: usize, Tracked(space): Tracked<&Space>)
    -> bool
    requires space.pages(at as int, n as int),
{
    // SAFETY: the precondition.
    unsafe { mmap(at, n, prot, flags, fd, offset as i64) != usize::MAX }
}

/// `memset` with zero.
///
/// # Safety
/// As for `replace`. A page that the file is too short for, or that may not be
/// written, ends the process, as with musl.
#[verifier::external_body]
unsafe fn clear(at: usize, n: usize, Tracked(space): Tracked<&Space>)
    requires space.has(at as int, n as int),
{
    // SAFETY: the precondition.
    unsafe { ptr::write_bytes(ptr::with_exposed_provenance_mut::<u8>(at), 0, n) }
}

/// # Safety
/// As for `clear`.
#[verifier::external_body]
#[inline(always)]
unsafe fn word(at: usize, Tracked(space): Tracked<&Space>) -> usize
    requires space.has(at as int, 8),
{
    // SAFETY: the precondition.
    unsafe { ptr::with_exposed_provenance::<usize>(at).read_unaligned() }
}

/// `mprotect` that allows everything, for relocations of code.
///
/// # Safety
/// As for `replace`.
#[verifier::external_body]
unsafe fn open_up(at: usize, n: usize, Tracked(space): Tracked<&Space>) -> bool
    requires space.at() == at, space.len() == n,
{
    // SAFETY: the precondition.
    unsafe { mprotect(at, n, 7) == 0 }
}

/// `munmap`. It takes the range, so nothing of it is used afterwards.
#[verifier::external_body]
fn unmap(at: usize, n: usize, Tracked(space): Tracked<Space>)
    requires space.at() == at, space.len() == n,
{
    // SAFETY: the whole range is given up, and this load failed.
    unsafe { munmap(at, n) };
}

}
const _: () = assert!(size_of::<Ehdr>() == FILE);
