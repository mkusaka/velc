use crate::{checks, errno::set_errno, seen, vm};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::{c_int, c_void};
use core::ptr;

unsafe extern "C" {
    fn __getauxval(tag: usize) -> usize;
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
}
/// The same operation as a cancellation point.
#[inline(always)]
fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) }
}

#[inline(always)]
pub(crate) fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax") n => r, in("rdi") a, in("rsi") b, in("rdx") c,
             in("r10") d, in("r8") e, in("r9") f, lateout("rcx") _, lateout("r11") _,
             options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                crate::arch::Word::word(e),
                crate::arch::Word::word(f),
            ) as _;
        }
    }
    r
}

#[inline(always)]
pub(crate) fn call(n: usize, a: usize, b: usize, c: usize) -> usize {
    raw(n, a, b, c, 0, 0, 0)
}
#[inline(always)]
pub(crate) fn errno(err: c_int) -> isize {
    set_errno(err);
    -1
}
#[inline(always)]
pub(crate) fn ret(raw: usize) -> isize {
    let err = checks::error(raw);
    if err != 0 { errno(err) } else { raw as isize }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_syscall_return(value: usize) -> isize {
    ret(value)
}

/// # Safety
/// A fixed address mapping may replace live memory. Call only under the
/// native mmap lifetime, pointer and sharing contracts, after velc startup.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __mmap(
    addr: *mut c_void,
    n: usize,
    prot: c_int,
    flags: c_int,
    fd: c_int,
    off: i64,
) -> *mut c_void {
    let check = checks::mmap_validate(n, off);
    if check != 0 {
        return ptr::with_exposed_provenance_mut(errno(check) as usize);
    }
    if flags & 0x10 != 0 {
        // SAFETY: once in this call from C.
        vm::wait(unsafe { seen::comer() });
    }
    let r = raw(
        9,
        addr as usize,
        n,
        prot as usize,
        flags as usize,
        fd as usize,
        off as usize,
    );
    let e = checks::mmap_errno(checks::error(r), addr.addr(), flags);
    if e != 0 {
        return ptr::with_exposed_provenance_mut(errno(e) as usize);
    }
    ptr::with_exposed_provenance_mut(r)
}

// The publicly named C varargs entry below forwards only a defined or
// explicitly-zeroed fifth register. Linux owns mapping relocation/content.
#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_mremap(
    old: usize,
    old_len: usize,
    new_len: usize,
    flags: c_int,
    fifth: usize,
) -> *mut c_void {
    let dst = match checks::mremap_plan(new_len, flags, fifth) {
        Ok(dst) => dst,
        Err(e) => return ptr::with_exposed_provenance_mut(errno(e) as usize),
    };
    if flags & 2 != 0 {
        // SAFETY: once in this call from C.
        vm::wait(unsafe { seen::comer() });
    }
    ptr::with_exposed_provenance_mut(
        ret(raw(25, old, old_len, new_len, flags as usize, dst, 0)) as usize
    )
}

/// # Safety
/// The mapping is owned by the caller. Changing its protection must not
/// invalidate live Rust references or any required thread/runtime mapping.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __mprotect(addr: *mut c_void, n: usize, prot: c_int) -> c_int {
    let plan = checks::protect_pages(addr.addr(), n, page_size() as usize);
    ret(call(10, plan.start, plan.length, prot as usize)) as c_int
}

/// # Safety
/// The mapping is owned by the caller and no live aliases survive unmapping.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __munmap(addr: *mut c_void, n: usize) -> c_int {
    // SAFETY: once in this call from C.
    vm::wait(unsafe { seen::comer() });
    ret(call(11, addr as usize, n, 0)) as c_int
}

#[repr(C)]
pub struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}
const _: () = assert!(size_of::<PollFd>() == 8);
const _: () = assert!(core::mem::offset_of!(PollFd, revents) == 6);

/// # Safety
/// fds points to n readable/writable pollfd records or is null if n is zero.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn poll(fds: *mut PollFd, n: usize, timeout: c_int) -> c_int {
    ret(point(7, fds as usize, n, timeout as usize, 0, 0, 0)) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn pause() -> c_int {
    ret(point(34, 0, 0, 0, 0, 0, 0)) as c_int
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn gettid() -> c_int {
    ret(call(186, 0, 0, 0)) as c_int
}

// The SysV entry forwards the option and four unsigned-long varargs.
// As with the upstream C entry, callers supply four suitably typed words
// (including zeroes for arguments unused by their selected option).
#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_prctl(option: c_int, a: usize, b: usize, c: usize, d: usize) -> c_int {
    let [n, option, a, b, c, d] = checks::prctl_words(option, a, b, c, d);
    ret(raw(n, option, a, b, c, d, 0)) as c_int
}

// The kernel has this operation on x86 only.
#[cfg(target_arch = "x86_64")]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn arch_prctl(option: c_int, arg: usize) -> c_int {
    let [n, option, arg] = checks::arch_prctl_words(option, arg);
    ret(call(n, option, arg, 0)) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn personality(persona: usize) -> c_int {
    let [n, persona] = checks::personality_words(persona);
    ret(call(n, persona, 0, 0)) as c_int
}

const F_SETLKW: i32 = 7;
const F_GETOWN: i32 = 9;
const F_GETOWN_EX: i32 = 16;
const F_DUPFD: usize = 0;
const F_SETFD: usize = 2;
const FD_CLOEXEC: usize = 1;
const F_DUPFD_CLOEXEC: i32 = 1030;
#[repr(C)]
struct Owner {
    kind: i32,
    pid: i32,
}

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_fcntl(fd: c_int, cmd: c_int, arg: usize) -> c_int {
    let arg = checks::fcntl_arg(cmd, arg);
    let d = fd as usize;
    let plan = checks::fcntl_plan(cmd);
    if matches!(plan, checks::FcntlPlan::Owner) {
        let mut owner = Owner { kind: 0, pid: 0 };
        let r = call(72, d, F_GETOWN_EX as usize, &raw mut owner as usize);
        if checks::error(r) == checks::EINVAL {
            return call(72, d, F_GETOWN as usize, arg) as c_int;
        }
        if r != 0 {
            return ret(r) as c_int;
        }
        return if owner.kind == 2 {
            owner.pid.wrapping_neg()
        } else {
            owner.pid
        };
    }
    if matches!(plan, checks::FcntlPlan::Duplicate) {
        let r = call(72, d, F_DUPFD_CLOEXEC as usize, arg);
        if checks::error(r) != checks::EINVAL {
            if checks::error(r) == 0 {
                let _ = call(72, r, F_SETFD, FD_CLOEXEC);
            }
            return ret(r) as c_int;
        }
        let probe = call(72, d, F_DUPFD_CLOEXEC as usize, 0);
        if checks::error(probe) != checks::EINVAL {
            if checks::error(probe) == 0 {
                let _ = call(3, probe, 0, 0);
            }
            return errno(checks::EINVAL) as c_int;
        }
        let r = call(72, d, F_DUPFD, arg);
        if checks::error(r) == 0 {
            let _ = call(72, r, F_SETFD, FD_CLOEXEC);
        }
        return ret(r) as c_int;
    }
    // Only waiting for a record lock is a cancellation point.
    if cmd == F_SETLKW {
        return ret(point(72, d, cmd as usize, arg, 0, 0, 0)) as c_int;
    }
    ret(call(72, d, cmd as usize, arg)) as c_int
}

fn limit(resource: usize) -> i64 {
    let mut limits = [0u64; 2];
    let p = limits.as_mut_ptr() as usize;
    let mut r = raw(302, 0, resource, 0, p, 0, 0);
    if checks::error(r) == 38 {
        r = call(97, resource, p, 0);
    }
    if ret(r) < 0 {
        -1
    } else {
        checks::long_limit(limits[0])
    }
}

// Linux x86-64 native sysinfo schema. Zeroing makes success independent of
// kernel padding writes; never consume fields on a syscall error.
#[repr(C)]
struct SysInfo {
    uptime: i64,
    loads: [u64; 3],
    total: u64,
    free: u64,
    shared: u64,
    buffers: u64,
    swap_total: u64,
    swap_free: u64,
    processes: u16,
    pad: u16,
    pad2: u32,
    high_total: u64,
    high_free: u64,
    unit: u32,
    pad3: u32,
}
const _: () = assert!(
    core::mem::size_of::<SysInfo>() == 112
        && core::mem::offset_of!(SysInfo, total) == 32
        && core::mem::offset_of!(SysInfo, free) == 40
        && core::mem::offset_of!(SysInfo, buffers) == 56
        && core::mem::offset_of!(SysInfo, unit) == 104
);
/// # Safety
/// On success the kernel writes its x86-64 sysinfo prefix. The caller
/// supplies sufficient writable native storage. The libc-reserved tail
/// is not read, pre-zeroed, or written by this wrapper.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __lsysinfo(out: *mut c_void) -> i32 {
    let [n, a, b, c] = checks::sysinfo_plan(out.expose_provenance());
    ret(call(n, a, b, c)) as i32
}

macro_rules! system_capacity {
    ($name:ident,$query:ident,$ty:ty) => {
        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub extern "C" fn $name() -> $ty {
            sysconf(checks::legacy_conf(checks::LegacyConf::$query)) as $ty
        }
    };
}
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.get_nprocs")]
pub extern "C" fn get_nprocs() -> i32 {
    sysconf(checks::legacy_conf(checks::LegacyConf::Online)) as i32
}
system_capacity!(get_nprocs_conf, Configured, i32);
system_capacity!(get_phys_pages, Total, i64);
system_capacity!(get_avphys_pages, Available, i64);

fn resident_pages(available: bool) -> i64 {
    let mut info: SysInfo = unsafe { core::mem::zeroed() };
    if unsafe { __lsysinfo((&raw mut info).cast()) } < 0 {
        return -1;
    }
    let page = page_size();
    checks::memory_pages(
        info.total,
        info.free,
        info.buffers,
        info.unit,
        available,
        page,
    )
}
/// The kernel always tells its page size.
fn page_size() -> u64 {
    // SAFETY: no pointer arguments.
    let size = unsafe { __getauxval(6) } as u64;
    size.max(checks::PAGE as u64)
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sysconf(name: c_int) -> i64 {
    match checks::extra_conf(name) {
        checks::ExtraConf::Constant(n) => return n,
        checks::ExtraConf::Memory(available) => return resident_pages(available),
        checks::ExtraConf::Existing => {}
    }
    match name {
        1 => limit(6), // _SC_CHILD_MAX
        4 => limit(7), // _SC_OPEN_MAX
        30 => page_size() as i64,
        83 | 84 => {
            let mut set = [0u8; 128];
            set[0] = 1;
            let _ = call(204, 0, set.len(), set.as_mut_ptr() as usize);
            checks::affinity_count(&set) as i64
        }
        249 | 250 => checks::signal_stack(unsafe { __getauxval(51) }, name == 250),
        _ => errno(checks::EINVAL) as i64,
    }
}

#[cfg(all(not(test), target_arch = "x86_64"))]
core::arch::global_asm!(
    ".text",
    ".hidden __velc_mremap,__mremap",
    ".globl __mremap",
    ".type __mremap,@function",
    "__mremap:",
    ".cfi_startproc",
    "test ecx,2",
    "jnz 1f",
    "xor r8d,r8d",
    "1:",
    "jmp __velc_mremap",
    ".cfi_endproc",
    ".size __mremap,.-__mremap",
    ".weak mremap",
    ".set mremap,__mremap",
    ".hidden __lsysinfo",
    ".weak sysinfo",
    ".set sysinfo, __lsysinfo",
    ".hidden __mmap",
    ".weak mmap",
    ".set mmap,__mmap",
    ".hidden __mprotect",
    ".weak mprotect",
    ".set mprotect,__mprotect",
    ".hidden __munmap",
    ".weak munmap",
    ".set munmap,__munmap",
    ".hidden __velc_prctl",
    ".section .text.prctl,\"ax\",@progbits",
    ".globl prctl",
    ".type prctl,@function",
    "prctl:",
    "jmp __velc_prctl",
    ".size prctl,.-prctl",
    ".hidden __velc_fcntl",
    ".section .text.fcntl,\"ax\",@progbits",
    ".globl fcntl",
    ".type fcntl,@function",
    "fcntl:",
    "jmp __velc_fcntl",
    ".size fcntl,.-fcntl",
    ".hidden __velc_syscall_return",
    ".section .text.syscall,\"ax\",@progbits",
    ".globl syscall",
    ".type syscall,@function",
    "syscall:",
    "mov rax, rdi",
    "mov rdi, rsi",
    "mov rsi, rdx",
    "mov rdx, rcx",
    "mov r10, r8",
    "mov r8, r9",
    "mov r9, [rsp+8]",
    "syscall",
    "mov rdi, rax",
    "jmp __velc_syscall_return",
    ".size syscall,.-syscall",
);
#[cfg(all(not(test), target_arch = "aarch64"))]
core::arch::global_asm!(
    ".text",
    ".hidden __velc_mremap,__mremap",
    ".globl __mremap",
    ".type __mremap,@function",
    "__mremap:",
    ".cfi_startproc",
    "tst w3, #2",
    "csel x4, x4, xzr, ne",
    "b __velc_mremap",
    ".cfi_endproc",
    ".size __mremap,.-__mremap",
    ".weak mremap",
    ".set mremap,__mremap",
    ".hidden __lsysinfo",
    ".weak sysinfo",
    ".set sysinfo, __lsysinfo",
    ".hidden __mmap",
    ".weak mmap",
    ".set mmap,__mmap",
    ".hidden __mprotect",
    ".weak mprotect",
    ".set mprotect,__mprotect",
    ".hidden __munmap",
    ".weak munmap",
    ".set munmap,__munmap",
    ".hidden __velc_prctl",
    ".section .text.prctl,\"ax\",%progbits",
    ".globl prctl",
    ".type prctl,@function",
    "prctl:",
    "b __velc_prctl",
    ".size prctl,.-prctl",
    ".hidden __velc_fcntl",
    ".section .text.fcntl,\"ax\",%progbits",
    ".globl fcntl",
    ".type fcntl,@function",
    "fcntl:",
    "b __velc_fcntl",
    ".size fcntl,.-fcntl",
    ".hidden __velc_syscall_return",
    ".section .text.syscall,\"ax\",%progbits",
    ".globl syscall",
    ".type syscall,@function",
    "syscall:",
    "mov x8, x0",
    "mov x0, x1",
    "mov x1, x2",
    "mov x2, x3",
    "mov x3, x4",
    "mov x4, x5",
    "mov x5, x6",
    "svc 0",
    "b __velc_syscall_return",
    ".size syscall,.-syscall",
);

#[cfg(kani)]
#[path = "../../../verification/bounded/linux.rs"]
mod bounded;
