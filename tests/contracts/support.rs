//! What the checks of the contracts share. It becomes the module `pbt` of the unit under test and
//! uses `core` and the C library that the unit belongs to, no crate.
//!
//! A case is a function of a tape of numbers. Whatever ends it badly, a wrong result, a signal or
//! an endless loop, it runs in a child process, so that the parent can make the tape smaller and
//! run it again. A number of zero always means the simplest choice.
use core::ffi::{c_int, c_uint, c_void};
use core::fmt::Write;

unsafe extern "C" {
    fn mmap(at: *mut c_void, n: usize, prot: c_int, flags: c_int, fd: c_int, off: i64) -> *mut c_void;
    fn mprotect(at: *mut c_void, n: usize, prot: c_int) -> c_int;
    fn fork() -> c_int;
    fn waitpid(pid: c_int, status: *mut c_int, flags: c_int) -> c_int;
    fn alarm(seconds: c_uint) -> c_uint;
    fn _exit(code: c_int) -> !;
    fn write(fd: c_int, from: *const c_void, n: usize) -> isize;
    static __start_velc_pbt: [Check; 0];
    static __stop_velc_pbt: [Check; 0];
}

const TAPE: usize = 480;
pub const PAGE: usize = 4096;
/// Bytes of an arena, between two pages that nobody can use.
pub const ARENA: usize = 2 * PAGE;
const ARENAS: usize = 3;

pub enum Outcome {
    Good,
    /// The inputs did not satisfy `requires`.
    Skipped,
    Bad(u32),
}

#[repr(C)]
pub struct Check {
    pub name: &'static str,
    pub cases: u32,
    pub run: fn(&mut Draw) -> Outcome,
}

/// `check!(NAME, CASES, |d| { ... })`: NAME is what the table of contracts calls it.
macro_rules! check {
    ($name:ident, $cases:expr, |$d:ident| $body:block) => {
        #[allow(unused_mut, unused_variables, unused_unsafe)]
        fn $name($d: &mut crate::pbt::Draw) -> crate::pbt::Outcome {
            unsafe { $body }
            #[allow(unreachable_code)]
            crate::pbt::Outcome::Good
        }
        const _: () = {
            #[used]
            #[unsafe(link_section = "velc_pbt")]
            static CHECK: crate::pbt::Check = crate::pbt::Check { name: stringify!($name), cases: $cases, run: $name };
        };
    };
}
/// A part of `requires` that the generator does not satisfy by itself.
macro_rules! given {
    ($holds:expr) => {
        if !($holds) {
            return crate::pbt::Outcome::Skipped;
        }
    };
}
/// A part of `ensures`.
macro_rules! ensure {
    ($holds:expr) => {
        if !($holds) {
            return crate::pbt::Outcome::Bad(line!());
        }
    };
}
pub(crate) use {check, ensure, given};

/// What parent and child share.
#[repr(C)]
struct Shared {
    tape: [u64; TAPE],
    used: usize,
    line: u32,
    good: u32,
    skipped: u32,
}

pub struct Draw {
    shared: *mut Shared,
    at: usize,
    seed: u64,
    replay: bool,
    base: *mut u8,
    before: *mut u8,
}

impl Draw {
    /// The next number of the tape.
    pub fn raw(&mut self) -> u64 {
        if self.at >= TAPE {
            return 0;
        }
        // SAFETY: the shared page is mapped, and only one process at a time writes to it.
        unsafe {
            let cell = &raw mut (*self.shared).tape[self.at];
            if !self.replay {
                self.seed = self.seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = self.seed;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                *cell = z ^ (z >> 31);
            }
            self.at += 1;
            (*self.shared).used = self.at;
            *cell
        }
    }

    pub fn bool(&mut self) -> bool {
        self.raw() & 1 == 1
    }

    /// From low to high, both included; the two ends come often.
    pub fn size(&mut self, low: usize, high: usize) -> usize {
        assert!(low <= high);
        let r = self.raw();
        let width = (high - low) as u64;
        low + match r % 8 {
            1 => width,
            2 => width.min(1),
            3 => width.saturating_sub(1),
            0 => 0,
            _ if width == u64::MAX => r >> 3,
            _ => (r >> 3) % (width + 1),
        } as usize
    }

    pub fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[(self.raw() % all.len() as u64) as usize]
    }

    /// Any number of 64 bits; the edges of every width come often.
    pub fn number(&mut self) -> u64 {
        const EDGES: [u64; 20] = [
            0, 1, 2, 0x7f, 0x80, 0xff, 0x100, 0x7fff, 0x8000, 0xffff, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff,
            0x1_0000_0000, i64::MAX as u64 - 1, i64::MAX as u64, 1 << 63, (1 << 63) + 1, u64::MAX - 1, u64::MAX,
        ];
        let r = self.raw();
        if r % 3 == 0 { EDGES[(r / 3 % 20) as usize] } else { r }
    }

    pub fn byte(&mut self) -> u8 {
        self.number() as u8
    }

    pub fn ordering(&mut self) -> core::sync::atomic::Ordering {
        use core::sync::atomic::Ordering::*;
        self.pick(&[Relaxed, Acquire, Release, AcqRel, SeqCst])
    }

    /// n bytes of arena k with an address that is a multiple of align: at the end, so that the
    /// byte after them faults, at the start, so that the one before does, or anywhere.
    pub fn place(&mut self, k: usize, n: usize, align: usize) -> *mut u8 {
        assert!(k < ARENAS && n <= ARENA && align.is_power_of_two() && align <= PAGE);
        let last = (ARENA - n) & !(align - 1);
        let at = match self.raw() {
            r if r % 4 == 0 => last,
            r if r % 4 == 1 => 0,
            r if r % 4 == 2 => last - (r as usize / 4 * align).min(last) % (64 * align).min(last + 1) & !(align - 1),
            r => r as usize / 4 % (last / align + 1) * align,
        };
        // SAFETY: at + n is at most the size of the arena.
        unsafe { self.arena(k).add(at) }
    }

    /// The first byte of an arena.
    pub fn arena(&self, k: usize) -> *mut u8 {
        assert!(k < ARENAS);
        // SAFETY: the mapping has this many arenas, each with a page before it and one after.
        unsafe { self.base.add(PAGE + k * (ARENA + 2 * PAGE)) }
    }

    /// Writes the bytes of arena k: zeros, one value, few values or any.
    pub fn fill(&mut self, k: usize) {
        let mut r = self.raw();
        let at = self.arena(k).cast::<u64>();
        let kind = r % 5;
        for i in 0..ARENA / 8 {
            r = r.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
            let any = r ^ (r >> 29);
            // SAFETY: inside the arena.
            unsafe {
                at.add(i).write(match kind {
                    0 => 0,
                    1 => u64::from(r >> 62 == 0) << (r >> 56 & 63),
                    2 => any & 0x0101_0101_0101_0101,
                    3 => any | 0x8080_8080_8080_8080,
                    _ => any,
                })
            };
        }
    }

    /// Remembers all arenas, for `kept` and `was`.
    pub fn remember(&mut self) {
        for k in 0..ARENAS {
            // SAFETY: both are ARENA bytes long and apart.
            unsafe { copy(self.arena(k), self.before.add(k * ARENA), ARENA) };
        }
    }

    /// The byte at p when `remember` was called.
    pub fn was(&self, p: *const u8) -> u8 {
        for k in 0..ARENAS {
            let i = (p as usize).wrapping_sub(self.arena(k) as usize);
            if i < ARENA {
                // SAFETY: inside the copy.
                return unsafe { self.before.add(k * ARENA + i).read() };
            }
        }
        panic!()
    }

    /// Whether every byte outside of [p, p + n) is as `remember` saw it.
    pub fn kept(&self, p: *const u8, n: usize) -> bool {
        (0..ARENAS).all(|k| {
            let (at, before) = (self.arena(k), self.before.wrapping_add(k * ARENA));
            (0..ARENA / 8).all(|w| {
                // SAFETY: inside the arena and its copy.
                let same = unsafe { at.cast::<u64>().add(w).read() == before.cast::<u64>().add(w).read() };
                same || (8 * w..8 * w + 8).all(|i| {
                    // SAFETY: the same.
                    let same = unsafe { at.add(i).read() == before.add(i).read() };
                    same || (at as usize + i).wrapping_sub(p as usize) < n
                })
            })
        })
    }
}

/// Byte by byte: the functions under test may be the usual ones.
unsafe fn copy(from: *const u8, to: *mut u8, n: usize) {
    for i in 0..n / 8 {
        // SAFETY: the caller has n bytes, a multiple of 8, on both sides.
        unsafe { to.cast::<u64>().add(i).write_volatile(from.cast::<u64>().add(i).read_volatile()) };
    }
}

struct Console;
impl Write for Console {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        // SAFETY: the string is readable.
        unsafe { write(1, s.as_ptr().cast(), s.len()) };
        Ok(())
    }
}

pub unsafe fn pages(n: usize) -> *mut u8 {
    // Shared, anonymous, readable and writable.
    // SAFETY: a new mapping.
    let p = unsafe { mmap(core::ptr::null_mut(), n, 3, 0x21, -1, 0) };
    assert!(p as isize != -1);
    p.cast()
}

/// Makes the page at p unusable.
pub unsafe fn close(p: *mut u8) {
    // SAFETY: the caller owns the page.
    assert!(unsafe { mprotect(p.cast(), PAGE, 0) } == 0);
}

/// The C library that the unit belongs to.
pub mod c {
    use super::{c_int, c_void};
    unsafe extern "C" {
        pub fn __errno_location() -> *mut c_int;
        pub fn malloc(n: usize) -> *mut u8;
        fn free(p: *mut u8);
        pub fn msync(at: *mut c_void, n: usize, flags: c_int) -> c_int;
        pub fn munmap(at: *mut c_void, n: usize) -> c_int;
        pub fn open(path: *const u8, flags: c_int, ...) -> c_int;
        pub fn close(fd: c_int) -> c_int;
        pub fn read(fd: c_int, to: *mut u8, n: usize) -> isize;
        pub fn write(fd: c_int, from: *const u8, n: usize) -> isize;
        pub fn lseek(fd: c_int, at: i64, from: c_int) -> i64;
        pub fn fcntl(fd: c_int, what: c_int, ...) -> c_int;
        pub fn pipe2(fds: *mut c_int, flags: c_int) -> c_int;
        pub fn memfd_create(name: *const u8, flags: u32) -> c_int;
        pub fn fork() -> c_int;
        pub fn waitpid(pid: c_int, status: *mut c_int, flags: c_int) -> c_int;
        pub fn _exit(code: c_int) -> !;
        pub fn syscall(number: i64, ...) -> i64;
        pub fn getppid() -> c_int;
        pub fn mkdir(path: *const u8, mode: u32) -> c_int;
        pub fn rmdir(path: *const u8) -> c_int;
        pub fn unlink(path: *const u8) -> c_int;
        pub fn symlink(to: *const u8, path: *const u8) -> c_int;
        pub fn chdir(path: *const u8) -> c_int;
        pub fn getcwd(to: *mut u8, n: usize) -> *mut u8;
        pub fn ftruncate(fd: c_int, n: i64) -> c_int;
    }
    /// The compiler must not leave out a block that is only made and freed, because then it
    /// takes for granted that there was memory.
    pub unsafe fn release(p: *mut u8) {
        // SAFETY: the caller's.
        unsafe { free(core::hint::black_box(p)) }
    }
}
pub fn errno_now() -> c_int {
    // SAFETY: errno of this thread.
    unsafe { *c::__errno_location() }
}
pub fn put_errno(e: c_int) {
    // SAFETY: errno of this thread.
    unsafe { *c::__errno_location() = e }
}
/// Whether some page of [p, p + n) is not mapped.
pub fn gone(p: *mut u8, n: usize) -> bool {
    // SAFETY: MS_ASYNC changes nothing.
    unsafe { c::msync(p.cast(), n, 1) == -1 && errno_now() == 12 }
}
/// A file without a name that has these bytes; it stands at its start.
pub fn file(from: &[u8]) -> c_int {
    // SAFETY: a new file, and the slice is readable.
    unsafe {
        let fd = c::memfd_create(c"pbt".as_ptr().cast(), 1);
        assert!(fd >= 0 && c::write(fd, from.as_ptr(), from.len()) == from.len() as isize && c::lseek(fd, 0, 0) == 0);
        fd
    }
}
/// A directory of its own for one case, whose files are named 0 to 9. It goes with the value; what
/// a case that crashed left there goes with the next case, because the name is that of the parent.
pub struct Folder([u8; 40], usize);
impl Folder {
    pub fn new() -> Self {
        // SAFETY: strings.
        unsafe {
            let mut f = Folder([0; 40], 0);
            f.1 = "/tmp/velc-pbt-".len();
            f.0[..f.1].copy_from_slice(b"/tmp/velc-pbt-");
            let parent = c::getppid();
            for shift in (0..32).step_by(4) {
                f.0[f.1] = b'a' + (parent >> shift & 15) as u8;
                f.1 += 1;
            }
            f.clear();
            assert!(c::mkdir(f.path().as_ptr(), 0o700) == 0);
            f
        }
    }
    /// Its path and a zero.
    pub fn path(&self) -> &[u8] {
        &self.0[..=self.1]
    }
    /// The path of file k and a zero.
    pub fn name(&self, k: usize) -> [u8; 40] {
        assert!(k < 10);
        let mut name = self.0;
        name[self.1] = b'/';
        name[self.1 + 1] = b'0' + k as u8;
        name
    }
    /// Makes file k, with n bytes.
    pub fn put(&self, k: usize, n: usize) {
        // SAFETY: strings; no memory of a file is used.
        unsafe {
            let fd = c::open(self.name(k).as_ptr(), 0o102 | 0x80000, 0o600);
            assert!(fd >= 0 && c::ftruncate(fd, n as i64) == 0 && c::close(fd) == 0);
        }
    }
    fn clear(&self) {
        // SAFETY: strings.
        unsafe {
            for k in 0..10 {
                c::unlink(self.name(k).as_ptr());
                c::rmdir(self.name(k).as_ptr());
            }
            c::rmdir(self.path().as_ptr());
        }
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        self.clear();
    }
}
/// Whether the current directory is the one with this path.
pub fn is_here(path: &[u8]) -> bool {
    let mut room = [0; 100];
    // SAFETY: the room is that long.
    unsafe { !c::getcwd(room.as_mut_ptr(), room.len()).is_null() && room.starts_with(path) }
}
/// Whether this descriptor is open.
pub fn is_open(fd: c_int) -> bool {
    // SAFETY: no memory is used.
    unsafe { c::fcntl(fd, 1) >= 0 }
}
/// A string of at most `most` bytes in arena k; now and then the zero is the last byte that is there.
pub fn some_string(d: &mut Draw, k: usize, most: usize) -> (*mut u8, usize) {
    d.fill(k);
    let n = d.size(0, most);
    let p = d.place(k, n + 1, 1);
    // SAFETY: n + 1 bytes of the arena.
    unsafe {
        p.add(n).write(0);
        let text = core::slice::from_raw_parts(p, n + 1);
        (p, text.iter().position(|b| *b == 0).unwrap())
    }
}

pub fn tracked<T>() -> vstd::prelude::Tracked<T> {
    vstd::prelude::Tracked::assume_new()
}
pub fn ghost<T>() -> vstd::prelude::Ghost<T> {
    vstd::prelude::Ghost::assume_new()
}

/// Runs in a child: the tape as it is, or many new cases. 0 is good; -1 tells that it did not end by itself.
unsafe fn child(check: &Check, d: &mut Draw, cases: u32) -> c_int {
    // SAFETY: the shared page is mapped; fork has no other threads to care about.
    unsafe {
        (*d.shared).line = 0;
        let pid = fork();
        if pid == 0 {
            alarm(if cases == 0 { 5 } else { 60 });
            for _ in 0..cases.max(1) {
                d.at = 0;
                // Nothing may depend on the case before.
                for k in 0..ARENAS {
                    for i in 0..ARENA / 8 {
                        d.arena(k).cast::<u64>().add(i).write_volatile(0);
                    }
                }
                match (check.run)(d) {
                    Outcome::Good => (*d.shared).good += 1,
                    Outcome::Skipped => (*d.shared).skipped += 1,
                    Outcome::Bad(line) => {
                        (*d.shared).line = line;
                        _exit(1)
                    }
                }
            }
            _exit(0)
        }
        let mut status = 0;
        while waitpid(pid, &mut status, 0) != pid {}
        status
    }
}

/// Makes the tape smaller as long as the case still fails: without some of its numbers, or with
/// smaller ones. Returns the status of the last failure, or 0 if the first tape does not fail again.
unsafe fn shrink(check: &Check, d: &mut Draw) -> c_int {
    // SAFETY: as in `child`.
    unsafe {
        d.replay = true;
        let mut best = (*d.shared).tape;
        let mut n = (*d.shared).used;
        let mut runs = 0;
        let mut fails = |d: &mut Draw, tape: &[u64; TAPE]| {
            runs += 1;
            (*d.shared).tape = *tape;
            runs < 10_000 && child(check, d, 0) != 0
        };
        if !fails(d, &best) {
            return 0;
        }
        loop {
            let before = best;
            for cut in [16, 8, 4, 3, 2, 1] {
                let mut i = 0;
                while i + cut <= n {
                    let mut tape = best;
                    tape.copy_within(i + cut.., i);
                    tape[TAPE - cut..].fill(0);
                    if tape != best && fails(d, &tape) {
                        best = tape;
                        n = (n - cut).min((*d.shared).used);
                    } else {
                        i += 1;
                    }
                }
            }
            for i in 0..n {
                let mut try_one = |d: &mut Draw, v: u64| {
                    let mut tape = best;
                    tape[i] = v;
                    let smaller = v < best[i] && fails(d, &tape);
                    if smaller {
                        best = tape;
                    }
                    smaller
                };
                if (0..24).any(|v| try_one(d, v)) {
                    continue;
                }
                let mut step = before[i];
                while step != 0 {
                    if !try_one(d, before[i].saturating_sub(step)) {
                        step /= 2;
                    } else {
                        break;
                    }
                }
            }
            if best == before {
                break;
            }
        }
        (*d.shared).tape = best;
        let status = child(check, d, 0);
        n = (*d.shared).used;
        while n > 0 && best[n - 1] == 0 {
            n -= 1;
        }
        (*d.shared).used = n;
        status
    }
}

/// `NAME...` runs these checks, nothing all of them; `seed=N`, `times=N` and `most=N` cases change how.
#[unsafe(no_mangle)]
unsafe extern "C" fn main(argc: c_int, argv: *const *const core::ffi::c_char) -> c_int {
    // SAFETY: the start code gives argc strings; the linker makes the two ends of the section.
    unsafe {
        let words = || (1..argc as usize).map(|i| core::ffi::CStr::from_ptr(*argv.add(i)).to_str().unwrap());
        let number = |key: &str| words().find_map(|w| w.strip_prefix(key)).map(|v| v.parse::<u64>().unwrap());
        let (seed, times) = (number("seed=").unwrap_or(1), number("times=").unwrap_or(1));
        let most = number("most=").map_or(u32::MAX, |n| n as u32);
        let first = (&raw const __start_velc_pbt).cast::<Check>();
        let count = ((&raw const __stop_velc_pbt) as usize - first as usize) / size_of::<Check>();
        let base = pages(ARENAS * (ARENA + 2 * PAGE));
        for k in 0..ARENAS {
            for at in [k * (ARENA + 2 * PAGE), k * (ARENA + 2 * PAGE) + PAGE + ARENA] {
                close(base.add(at));
            }
        }
        let shared = pages(PAGE).cast::<Shared>();
        let mut d = Draw { shared, at: 0, seed: 0, replay: false, base, before: pages(ARENAS * ARENA) };
        let mut failed = 0;
        for check in core::slice::from_raw_parts(first, count) {
            if words().any(|w| !w.contains('=')) && !words().any(|w| w == check.name) {
                continue;
            }
            shared.write_bytes(0, 1);
            d.seed = check.name.bytes().fold(seed, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
            d.replay = false;
            let mut status = child(check, &mut d, check.cases.saturating_mul(times as u32).min(most));
            let (good, skipped, seen) = ((*shared).good, (*shared).skipped, status);
            if status != 0 {
                failed = 1;
                let line = (*shared).line;
                status = shrink(check, &mut d);
                let _ = write!(Console, "FAIL {} after {good} cases: status {seen:#x}, ", check.name);
                if status == 0 {
                    let _ = writeln!(Console, "line {line}, not found again");
                    continue;
                }
                let _ = write!(Console, "smallest: status {status:#x}, line {}, tape", (*shared).line);
                for i in 0..(*shared).used {
                    let _ = write!(Console, " {:#x}", (*shared).tape[i]);
                }
                let _ = writeln!(Console, " and zeros");
            } else {
                let _ = writeln!(Console, "{} {} {good} cases, {skipped} skipped", if good > 0 { "ok" } else { "FAIL" }, check.name);
                failed |= c_int::from(good == 0);
            }
        }
        failed
    }
}
