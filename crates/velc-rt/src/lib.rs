#![deny(unsafe_op_in_unsafe_fn)]

// Linux x86-64 native, static ET_EXEC only. This module must not be loaded into
// another libc's process: its errno slot and TLS initialization are velc-owned.
use crate::auxv as initial;
use crate::exit_plan::{self as hooks, Drain, Phase, Register};
use crate::startup_checks::{self as checks, PhdrKind};
use core::arch::asm;
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
use vstd::prelude::Ghost;

const EBUSY: usize = 16;
const EINVAL: usize = 22;
const EINTR: c_int = 4;
const ENOSYS: c_int = 38;
const EOPNOTSUPP: usize = 95;

#[inline(always)]
fn syscall6(nr: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let out;
    // Linux syscall ABI: rcx and r11 are clobbered. No nomem/pure: the kernel
    // can access the supplied buffers and change externally observable state.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax") nr => out, in("rdi") a, in("rsi") b,
             in("rdx") c, in("r10") d, in("r8") e, in("r9") f,
             lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(nr),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                crate::arch::Word::word(e),
                crate::arch::Word::word(f),
            ) as _;
        }
    }
    out
}
#[inline(always)]
fn syscall3(nr: usize, a: usize, b: usize, c: usize) -> usize {
    syscall6(nr, a, b, c, 0, 0, 0)
}
unsafe extern "C" {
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
fn errno_pointer() -> *mut c_int {
    let tc: *mut u8;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {}, fs:[0]", out(reg) tc, options(nostack, readonly, preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tc = crate::arch::thread_record();
        }
    }
    tc.wrapping_add(checks::ERRNO_OFFSET).cast()
}
#[inline(always)]
fn failed(result: usize) -> bool {
    checks::errno_from_raw(result) != 0
}
#[inline(always)]
fn wrap(result: usize) -> isize {
    let (value, error) = checks::wrap_result(result);
    if error != 0 {
        unsafe { errno_pointer().write(error) };
    }
    value
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __errno_location() -> *mut c_int {
    errno_pointer()
}

// The library's own file access is never a cancellation point, so buffers,
// locks and descriptors it holds cannot be abandoned half way.
#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __velc_read_plain, __velc_write_plain",
    ".hidden __velc_close_plain, __velc_open_plain",
);
#[cfg(not(test))]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_read_plain(fd: c_int, buf: *mut c_void, len: usize) -> isize {
    wrap(syscall3(0, fd as usize, buf as usize, len))
}
#[cfg(not(test))]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_write_plain(fd: c_int, buf: *const c_void, len: usize) -> isize {
    wrap(syscall3(1, fd as usize, buf as usize, len))
}
#[cfg(not(test))]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_close_plain(fd: c_int) -> c_int {
    closed(syscall3(3, fd as usize, 0, 0))
}
#[cfg(not(test))]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_open_plain(path: *const c_char, flags: c_int, mode: u32) -> c_int {
    let call = checks::open_args(None, path as usize, flags, mode);
    opened(syscall3(call.nr, call.a, call.b, call.c), flags)
}

/// # Safety
/// If the kernel reads bytes from fd, buf must be valid for exclusive writes of len bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn read(fd: c_int, buf: *mut c_void, len: usize) -> isize {
    wrap(point(0, fd as usize, buf as usize, len, 0, 0, 0))
}

/// # Safety
/// buf must be readable by the kernel for len bytes when fd accepts the write.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn write(fd: c_int, buf: *const c_void, len: usize) -> isize {
    wrap(point(1, fd as usize, buf as usize, len, 0, 0, 0))
}

/// # Safety
/// If the kernel reads bytes from fd, buf must be valid for exclusive writes of len bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pread(fd: c_int, buf: *mut c_void, len: usize, offset: i64) -> isize {
    wrap(point(
        17,
        fd as usize,
        buf as usize,
        len,
        offset as usize,
        0,
        0,
    ))
}

/// # Safety
/// buf must be readable by the kernel for len bytes when fd accepts the write.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pwrite(fd: c_int, buf: *const c_void, len: usize, offset: i64) -> isize {
    // The offset counts for a descriptor with O_APPEND too, but the kernel does
    // so only if it is told. -1 would mean the current position.
    const NO_APPEND: usize = 0x20;
    let part = [buf as usize, len];
    let at = if offset == -1 { -2 } else { offset };
    let r = point(
        328,
        fd as usize,
        part.as_ptr() as usize,
        1,
        at as usize,
        (at >> 32) as usize,
        NO_APPEND,
    );
    let refused = 0usize.wrapping_sub(EOPNOTSUPP);
    if r != refused && r != 0usize.wrapping_sub(ENOSYS as usize) {
        return wrap(r);
    }
    // An old kernel would append.
    let flags = syscall3(72, fd as usize, 3, 0);
    if failed(flags) || flags & 0x400 != 0 {
        return wrap(refused);
    }
    wrap(point(18, fd as usize, buf as usize, len, at as usize, 0, 0))
}

/// # Safety
/// Must run after velc initialized the static process runtime.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn close(fd: c_int) -> c_int {
    // Pending asynchronous operations on the descriptor are canceled first.
    #[cfg(not(test))]
    // SAFETY: async-signal-safe; it returns the descriptor unchanged.
    let fd = unsafe { __velc_aio_close(fd) };
    closed(point(3, fd as usize, 0, 0, 0, 0, 0))
}
#[cfg(not(test))]
unsafe extern "C" {
    fn __velc_aio_close(fd: c_int) -> c_int;
}
// The aio member overrides this when a program uses it. The argument register
// already is the result register on AArch64.
#[cfg(not(test))]
core::arch::global_asm!(
    ".pushsection .text.__velc_aio_close_default,\"ax\",@progbits",
    ".weak __velc_aio_close",
    ".hidden __velc_aio_close",
    ".type __velc_aio_close,@function",
    "__velc_aio_close:",
    #[cfg(target_arch = "x86_64")]
    "mov eax, edi",
    "ret",
    ".size __velc_aio_close,.-__velc_aio_close",
    ".popsection",
);
fn closed(r: usize) -> c_int {
    // Linux has already released the descriptor on EINTR; musl treats this as
    // success. Retrying would risk closing an unrelated descriptor.
    if r == 0usize.wrapping_sub(EINTR as usize) {
        0
    } else {
        wrap(r) as c_int
    }
}

#[cfg_attr(not(test), unsafe(export_name = "__lseek"))]
pub extern "C" fn lseek(fd: c_int, offset: i64, whence: c_int) -> i64 {
    wrap(syscall3(8, fd as usize, offset as usize, whence as usize)) as i64
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getpid() -> c_int {
    checks::pid_word(syscall3(39, 0, 0, 0))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getppid() -> c_int {
    checks::pid_word(syscall3(110, 0, 0, 0))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn dup(fd: c_int) -> c_int {
    wrap(syscall3(32, fd as usize, 0, 0)) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn dup2(fd: c_int, dest: c_int) -> c_int {
    let mut r = syscall3(33, fd as usize, dest as usize, 0);
    while r == 0usize.wrapping_sub(EBUSY) {
        r = syscall3(33, fd as usize, dest as usize, 0);
    }
    wrap(r) as c_int
}

/// # Safety
/// pathname must be a readable NUL-terminated string if used by the kernel.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn unlinkat(dirfd: c_int, pathname: *const c_char, flags: c_int) -> c_int {
    wrap(syscall3(
        263,
        dirfd as usize,
        pathname as usize,
        flags as usize,
    )) as c_int
}

/// # Safety
/// pathname must be a readable NUL-terminated string if used by the kernel.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn unlink(pathname: *const c_char) -> c_int {
    wrap(syscall3(87, pathname as usize, 0, 0)) as c_int
}

/// # Safety
/// fd must be valid for exclusive writes of two c_int values.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pipe(fd: *mut c_int) -> c_int {
    wrap(syscall3(22, fd as usize, 0, 0)) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fsync(fd: c_int) -> c_int {
    wrap(point(74, fd as usize, 0, 0, 0, 0, 0)) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn _Exit(status: c_int) -> ! {
    let _ = syscall3(231, status as usize, 0, 0);
    loop {
        let _ = syscall3(60, status as usize, 0, 0);
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn _exit(status: c_int) -> ! {
    _Exit(status)
}

type Hook = unsafe extern "C" fn();

// Static applications may not need stdio. The linked real stdio owner (when
// present) overrides this hidden weak no-op. Ordinary exit alone calls it.
core::arch::global_asm!(
    ".pushsection .text.__velc_stdio_exit_default,\"ax\",@progbits",
    ".weak __velc_stdio_exit",
    ".hidden __velc_stdio_exit",
    ".type __velc_stdio_exit,@function",
    "__velc_stdio_exit:",
    "ret",
    ".size __velc_stdio_exit,.-__velc_stdio_exit",
    ".popsection",
);

unsafe extern "C" {
    static __init_array_start: Hook;
    static __init_array_end: Hook;
    static __fini_array_start: Hook;
    static __fini_array_end: Hook;
    fn __velc_init_optional();
    fn __velc_fini_optional();
    fn __velc_stdio_exit();
}

#[path = "program_name.rs"]
mod program_name;

// The original process thread exposes the strong historical data object.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub static mut h_errno: c_int = 0;

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __h_errno_location() -> *mut c_int {
    let tp = current_tp();
    let stack = unsafe { tp.add(88).cast::<usize>().read() };
    if let Some(offset) = checks::host_error_offset(stack) {
        unsafe { tp.add(offset).cast() }
    } else {
        &raw mut h_errno
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub static mut __environ: *mut *mut c_char = ptr::null_mut();

#[cfg_attr(not(test), unsafe(no_mangle))]
pub static mut __stack_chk_guard: usize = 0;
static mut AUXV: *const usize = ptr::null();

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __stack_chk_fail() -> ! {
    // Same termination class as musl crash on x86-64.
    #[cfg(target_arch = "x86_64")]
    unsafe {
        asm!("hlt", "ud2", options(noreturn, nostack))
    }
    // musl stores to address zero here, so the process dies of SIGSEGV.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        asm!("strb wzr, [{z}]", "brk #1", z = in(reg) 0usize, options(noreturn, nostack))
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __getauxval(key: usize) -> usize {
    // AUXV is the kernel's terminated vector retained at initial startup.
    if key == 23 {
        return usize::from(unsafe { SECURE });
    }
    let (value, error) = unsafe { initial::lookup(AUXV, key, Ghost::assume_new()) };
    if error != 0 {
        unsafe { errno_pointer().write(error) };
    }
    value
}

/// # Safety
/// Requires velc startup and the process-owned initialized callback state.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn exit(status: c_int) -> ! {
    // As in musl, the first caller finishes the process. Its own nested call
    // is fatal and every other thread waits for the end.
    static OWNER: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
    // Not by a system call: a filter may allow little more than `exit_group`.
    // SAFETY: the record of the calling thread has its number from its start.
    let own = unsafe { current_tp().add(checks::TID_OFFSET).cast::<u32>().read() };
    let order = core::sync::atomic::Ordering::SeqCst;
    if let Err(owner) = OWNER.compare_exchange(0, own, order, order) {
        if owner == own {
            __stack_chk_fail();
        }
        loop {
            let _ = syscall3(34, 0, 0, 0);
        }
    }
    unsafe { run_exit_hooks() };
    // SAFETY: the linker sorts and bounds the arrays, and publishes the
    // corresponding region endpoints even if there are no entries.
    unsafe {
        let mut p = &raw const __fini_array_end;
        let start = &raw const __fini_array_start;
        while p.addr() > start.addr() {
            p = p.wrapping_sub(1);
            (p.read())();
        }
        __velc_fini_optional();
        __velc_stdio_exit();
    }
    _Exit(status)
}

#[repr(C)]
struct Phdr {
    kind: u32,
    flags: u32,
    offset: usize,
    vaddr: usize,
    paddr: usize,
    filesz: usize,
    memsz: usize,
    align: usize,
}

const _: () = assert!(size_of::<Phdr>() == checks::PHDR_BYTES);
const _: () = assert!(align_of::<Phdr>() == checks::PHDR_ALIGN);

#[derive(Copy, Clone)]
struct Template {
    source: usize,
    initialized: usize,
    bytes: usize,
    offset: usize,
    align: usize,
    envelope: usize,
    present: bool,
    canary: usize,
}
static mut TLS_TEMPLATE: Option<Template> = None;
#[unsafe(no_mangle)]
static __velc_live_threads: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(1);
/// The words of `velc-lock/src/vm.rs`.
#[unsafe(no_mangle)]
static __velc_vm_lock: [core::sync::atomic::AtomicI32; 2] =
    [const { core::sync::atomic::AtomicI32::new(0) }; 2];
/// The lock and the list of `velc-lock/src/threads.rs`.
#[unsafe(no_mangle)]
static __velc_threads_lock: core::sync::atomic::AtomicI32 = core::sync::atomic::AtomicI32::new(0);
#[unsafe(no_mangle)]
static __velc_threads_first: core::sync::atomic::AtomicUsize =
    core::sync::atomic::AtomicUsize::new(0);

#[cfg(target_arch = "aarch64")]
#[path = "loaded.rs"]
mod loaded;

// Single-thread identity changes are serialized with native thread creation.
#[unsafe(no_mangle)]
static __velc_xid_mode: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[unsafe(no_mangle)]
extern "C" fn __velc_initial_auxv() -> *const usize {
    // It is initialized before calling C main and never changed afterwards;
    // unlike environ, this always denotes the original initial vector.
    unsafe { AUXV }
}

core::arch::global_asm!(
    ".hidden __velc_live_threads",
    ".hidden __velc_vm_lock",
    ".hidden __velc_threads_lock",
    ".hidden __velc_threads_first",
    ".hidden __velc_cancel_lease_fork_child",
    ".hidden __velc_xid_mode",
    ".hidden __velc_initial_auxv",
    ".hidden __velc_thread_allocate",
    ".hidden __velc_tsd_slots",
    ".hidden __velc_after_fork"
);

#[inline(always)]
fn current_tp() -> *mut u8 {
    let tp: *mut u8;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {}, fs:[0]",out(reg) tp,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tp = crate::arch::thread_record();
        }
    }
    tp
}

// Raw copy of a validated mapped TLS file image. Use MaybeUninit so C object
// padding never has to be interpreted as an initialized Rust byte. The CRT is
// single-threaded until startup constructors; worker population uses the frozen source.
#[inline(always)]
unsafe fn copy_template(source: usize, dst: usize, n: usize) {
    let from = ptr::with_exposed_provenance::<core::mem::MaybeUninit<u8>>(source);
    let to = ptr::with_exposed_provenance_mut::<core::mem::MaybeUninit<u8>>(dst);
    for i in 0..n {
        // No library dispatch during initial record allocation before FS exists.
        unsafe { to.add(i).write_volatile(from.add(i).read_volatile()) };
    }
}

// The public ABI stays at the beginning of the block, with private data
// after its last byte. All records use the executable's pristine PT_TLS
// template, never the parent's mutable TLS or BSS. No libc or panic path
// may run before FS has been set.
unsafe fn populate(template: &Template, initialize: bool) -> usize {
    let map = syscall6(9, 0, template.envelope, 3, 0x22, usize::MAX, 0);
    if failed(map) || map == 0 {
        return 0;
    }
    unsafe { populate_at(map, template, initialize) }
}

/// Makes a record in the fresh mapping `map`, which is released on failure.
#[inline(never)]
unsafe fn populate_at(map: usize, template: &Template, initialize: bool) -> usize {
    #[cfg(target_arch = "aarch64")]
    let created = crate::tls_above::place(
        map,
        template.envelope,
        template.offset,
        template.bytes,
        template.align,
    )
    .map(|p| checks::Record {
        tp: p.record,
        image: p.image,
        dtv: p.record + checks::DTV_OFFSET,
        keys: p.record + checks::KEYS_OFFSET,
        clear: p.record + checks::CLEARTID_OFFSET,
    });
    #[cfg(target_arch = "x86_64")]
    let created = checks::new_record(
        map,
        template.envelope,
        template.offset,
        template.align,
        template.source,
        template.initialized,
    );
    let Some(r) = created else {
        let _ = syscall3(11, map, template.envelope, 0);
        return 0;
    };
    let tp = ptr::with_exposed_provenance_mut::<u8>(r.tp);
    if initialize && template.initialized != 0 {
        unsafe { copy_template(template.source, r.image, template.initialized) }
    }
    #[cfg(target_arch = "aarch64")]
    if initialize {
        unsafe { loaded::startup_images(r.tp) };
    }
    unsafe {
        tp.cast::<usize>().write(r.tp);
        tp.add(8).cast::<usize>().write(r.dtv);
        tp.add(16).cast::<usize>().write(r.tp);
        tp.add(24).cast::<usize>().write(r.tp);
        tp.add(checks::CANARY_OFFSET)
            .cast::<usize>()
            .write(template.canary);
        tp.add(56).cast::<i32>().write(2);
        super::cancel_state::CancelState::initialize_at(tp);
        tp.add(128).cast::<usize>().write(r.keys);
        let Some((head, _, _)) = checks::robust_words(r.tp) else {
            let _ = syscall3(11, map, template.envelope, 0);
            return 0;
        };
        ptr::with_exposed_provenance_mut::<usize>(head).write(head);
        tp.add(checks::DTV_OFFSET)
            .cast::<usize>()
            .write(usize::from(template.present));
        tp.add(checks::DTV_IMAGE)
            .cast::<usize>()
            .write(if template.present { r.image } else { 0 });
        tp.add(216).cast::<usize>().write(map);
        tp.add(224).cast::<usize>().write(template.envelope);
        ptr::with_exposed_provenance_mut::<i32>(r.clear).write(1);
        tp.add(304).cast::<usize>().write(template.bytes);
    }
    r.tp
}

/// The record of a new thread. The `room` bytes before its mapping, whole
/// pages, are for the stack: one mapping for both costs one system call less
/// when it is made and one when it is released. The first `guard` bytes of
/// them cannot be accessed.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_thread_allocate(room: usize, guard: usize) -> usize {
    let Some(template) = (unsafe { TLS_TEMPLATE }) else {
        return 0;
    };
    let Some(whole) = room.checked_add(template.envelope) else {
        return 0;
    };
    // Private, anonymous and, for a stack, MAP_STACK.
    let flags = if room == 0 { 0x22 } else { 0x20022 };
    let map = syscall6(9, 0, whole, 3, flags, usize::MAX, 0);
    if failed(map) || map == 0 {
        return 0;
    }
    if guard != 0 && syscall3(10, map, guard, 0) != 0 {
        let _ = syscall3(11, map, whole, 0);
        return 0;
    }
    let record = unsafe { populate_at(map + room, &template, true) };
    if record == 0 && room != 0 {
        let _ = syscall3(11, map, room, 0);
    }
    #[cfg(target_arch = "aarch64")]
    if record != 0 {
        let p = ptr::with_exposed_provenance_mut::<u8>(record);
        if !unsafe { loaded::dynamic_images(p) } {
            unsafe {
                loaded::drop_images(p);
                let _ = syscall3(11, map, whole, 0);
            }
            return 0;
        }
    }
    record
}

/// Undo `__velc_thread_allocate`, apart from the record, for a thread that
/// never ran.
#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_thread_abandon(record: usize) {
    unsafe { loaded::drop_images(ptr::with_exposed_provenance_mut(record)) }
}
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(".hidden __velc_thread_abandon");

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tsd_slots() -> *mut c_void {
    ptr::with_exposed_provenance_mut(checks::key_table(current_tp().expose_provenance()))
}

#[unsafe(no_mangle)]
static __velc_cancel_lease_fork_child: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(0);

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_after_fork() {
    __velc_cancel_lease_fork_child.store(1, core::sync::atomic::Ordering::Release);
    #[cfg(target_arch = "aarch64")]
    loaded::after_fork();
    unsafe { reset_thread_after_fork_or_start() };
}

unsafe fn reset_thread_after_fork_or_start() {
    use core::sync::atomic::Ordering;
    let tp = current_tp();
    let cell = unsafe { tp.add(checks::CLEARTID_OFFSET).cast::<i32>() };
    unsafe {
        cell.write(1);
    }
    let tid = syscall3(218, cell.expose_provenance(), 0, 0);
    if failed(tid) {
        _Exit(127);
    }
    unsafe {
        tp.add(checks::TID_OFFSET).cast::<i32>().write(tid as i32);
        super::cancel_state::CancelState::after_fork(tp);
        // fork does not inherit the kernel robust head. Never enqueue a
        // parent's process-shared owned lock in this child's private list.
        let Some((head, offset, pending)) = checks::robust_words(tp.expose_provenance()) else {
            _Exit(127);
        };
        ptr::with_exposed_provenance_mut::<usize>(head).write(head);
        ptr::with_exposed_provenance_mut::<isize>(offset).write(0);
        ptr::with_exposed_provenance_mut::<usize>(pending).write(0);
    }
    for word in &__velc_vm_lock {
        word.store(0, Ordering::Relaxed);
    }
    __velc_threads_lock.store(0, Ordering::Relaxed);
    __velc_threads_first.store(0, Ordering::Relaxed);
    __velc_live_threads.store(1, Ordering::SeqCst);
    __velc_xid_mode.store(0, Ordering::Release);
}

use super::dynamic_tls as dynamic;
use core::mem::MaybeUninit as Vacant;
use core::sync::atomic::{AtomicUsize, Ordering as Access};
static ACTIVE_ID: AtomicUsize = AtomicUsize::new(0);
static mut DEFINITIONS: [Vacant<dynamic::Definition>; 34] = [Vacant::uninit(); 34];

core::arch::global_asm!(
    ".hidden __velc_tls_install",
    ".hidden __velc_tls_next",
    ".hidden __velc_tls_drop"
);

// The loader serializes registrations. Once a descriptor is published,
// it is immutable and pinned, including after dlclose. Readers need only
// acquire the high-water mark, never a libc lock or malloc.
#[unsafe(no_mangle)]
extern "C" fn __velc_tls_next() -> usize {
    dynamic::next(ACTIVE_ID.load(Access::Acquire))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tls_install(
    id: usize,
    source: usize,
    files: usize,
    memory: usize,
    align: usize,
) -> bool {
    if id == 0 || id != __velc_tls_next() {
        return false;
    }
    let Some(def) = dynamic::define(source, files, memory, align) else {
        return false;
    };
    unsafe {
        (&raw mut DEFINITIONS)
            .cast::<dynamic::Definition>()
            .add(id)
            .write(def);
    }
    ACTIVE_ID.store(id, Access::Release);
    true
}

unsafe fn descriptor(id: usize) -> Option<dynamic::Definition> {
    let first = unsafe { TLS_TEMPLATE }?.present;
    if !dynamic::dynamic(first, id, ACTIVE_ID.load(Access::Acquire)) {
        return None;
    }
    Some(unsafe {
        (&raw const DEFINITIONS)
            .cast::<dynamic::Definition>()
            .add(id)
            .read()
    })
}
unsafe fn local_entry(tp: *mut u8, id: usize) -> *mut AtomicUsize {
    let dtv = unsafe { tp.add(checks::DTV_OFFSET) }.expose_provenance();
    ptr::with_exposed_provenance_mut(dynamic::offset(dtv, id))
}
unsafe fn release_image(image: usize, d: dynamic::Definition) {
    let p = ptr::with_exposed_provenance::<u8>(image);
    let (base, size) = unsafe {
        (
            p.sub(16).cast::<usize>().read_unaligned(),
            p.sub(8).cast::<usize>().read_unaligned(),
        )
    };
    if size != d.mapping || !dynamic::reclaim(image, base, d.memory, size) {
        _Exit(127);
    }
    let _ = syscall3(11, base, size, 0);
}
unsafe fn tls_image(tp: *mut u8, id: usize, d: dynamic::Definition) -> usize {
    // The only possible competitors are signal handlers on this thread.
    // Install the complete initialized bytes, then CAS-publish. If
    // reentered, discard a losing private mapping (no allocation lock).
    let atom = unsafe { &*local_entry(tp, id) };
    let current = atom.load(Access::Acquire);
    if current != 0 {
        return current;
    }
    let map = syscall6(9, 0, d.mapping, 3, 0x22, usize::MAX, 0);
    if failed(map) {
        _Exit(127);
    }
    let image = dynamic::place(map, d);
    if image == 0 {
        let _ = syscall3(11, map, d.mapping, 0);
        _Exit(127);
    }
    let p = ptr::with_exposed_provenance_mut::<u8>(image);
    unsafe {
        p.sub(16).cast::<usize>().write_unaligned(map);
        p.sub(8).cast::<usize>().write_unaligned(d.mapping);
        ptr::copy_nonoverlapping(ptr::with_exposed_provenance::<u8>(d.source), p, d.files);
    }
    let (chosen, release) = match atom.compare_exchange(0, image, Access::AcqRel, Access::Acquire) {
        Ok(_) => dynamic::select(true, image, 0),
        Err(previous) => dynamic::select(false, image, previous),
    };
    if release {
        unsafe {
            release_image(image, d);
        }
    }
    unsafe { &*local_entry(tp, 0) }.fetch_max(id, Access::Release);
    chosen
}

// Called by a worker after TSD callbacks with all signals blocked,
// and before relinquishing the thread record or the worker stack.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tls_drop() {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        loaded::drop_images(current_tp());
    }
    let tp = current_tp();
    let n = ACTIVE_ID.load(Access::Acquire);
    let mut i = 1usize;
    while i <= n {
        if let Some(entry) = unsafe { descriptor(i) } {
            let ptr = unsafe { &*local_entry(tp, i) }.swap(0, Access::AcqRel);
            if ptr != 0 {
                unsafe {
                    release_image(ptr, entry);
                }
            }
        }
        i += 1;
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __tls_get_addr(request: *const usize) -> *mut c_void {
    let tp = current_tp();
    let (id, offset) = unsafe { (request.read(), request.add(1).read()) };
    #[cfg(target_arch = "aarch64")]
    if let Some(address) = unsafe { loaded::address(id, offset) } {
        return ptr::with_exposed_provenance_mut(address);
    }
    let size = unsafe { tp.add(304).cast::<usize>().read() };
    let address = if size != 0 && id == 1 {
        checks::module_address(
            id,
            offset,
            unsafe { tp.add(checks::DTV_IMAGE).cast::<usize>().read() },
            size,
        )
    } else if let Some(d) = unsafe { descriptor(id) } {
        if offset >= d.memory {
            return ptr::null_mut();
        }
        dynamic::address(unsafe { tls_image(tp, id, d) }, offset, d.memory)
    } else {
        0
    };
    ptr::with_exposed_provenance_mut(address)
}

#[inline(never)]
unsafe fn init_tls(
    phdr: *const Phdr,
    num: usize,
    random: *const usize,
    bias: usize,
    loaded: bool,
    initialize: bool,
) {
    let mut image: *const u8 = ptr::null();
    let mut seen = false;
    let mut filesz = 0usize;
    let mut bytes = 0usize;
    let mut offset = 0usize;
    let mut align = checks::MIN_TP_ALIGN;
    // Bias is zero for ET_EXEC. ET_DYN is admitted only after the static PIE bootstrap.
    for i in 0..num {
        let ph = unsafe { &*phdr.add(i) };
        match checks::phdr_kind(ph.kind, ph.memsz, bias != 0, loaded) {
            PhdrKind::Reject => _Exit(127),
            PhdrKind::Ignore => continue,
            PhdrKind::Tls => {}
        }
        let Some(source) = checks::image_address(bias, ph.vaddr) else {
            _Exit(127)
        };
        let Some(plan) = checks::tls_plan(source, ph.filesz, ph.memsz, ph.align, seen) else {
            _Exit(127)
        };
        image = ptr::with_exposed_provenance(source);
        filesz = ph.filesz;
        bytes = ph.memsz;
        align = plan.align;
        #[cfg(target_arch = "x86_64")]
        {
            offset = plan.offset;
        }
        #[cfg(target_arch = "aarch64")]
        {
            let declared = if ph.align == 0 { 1 } else { ph.align };
            let Some(above) = crate::tls_above::image_offset(source, declared) else {
                _Exit(127)
            };
            offset = above;
        }
        seen = true;
    }
    #[cfg(target_arch = "x86_64")]
    let used = offset;
    #[cfg(target_arch = "aarch64")]
    let Some(used) = crate::tls_above::span(offset, bytes) else {
        _Exit(127)
    };
    let Some(total) = checks::tcb_envelope(used, align) else {
        _Exit(127)
    };
    let entropy = if random.is_null() {
        (&raw const __stack_chk_guard)
            .addr()
            .wrapping_mul(1_103_515_245)
    } else {
        unsafe { random.read_unaligned() }
    };
    let canary = checks::guard_from_entropy(entropy as u64) as usize;
    let template = Template {
        source: image.expose_provenance(),
        initialized: filesz,
        bytes,
        offset,
        align,
        envelope: total,
        present: seen,
        canary,
    };
    let tp = unsafe { populate(&template, initialize) };
    if tp == 0 {
        _Exit(127);
    }
    unsafe {
        TLS_TEMPLATE = Some(template);
        ACTIVE_ID.store(usize::from(seen), Access::Release);
        __stack_chk_guard = canary;
        IMAGE_BASE = bias;
        IMAGE_PHDR = phdr;
        IMAGE_COUNT = num;
    }
    // ARCH_SET_FS. All code before this point is audited to avoid FS loads.
    #[cfg(target_arch = "x86_64")]
    if syscall3(158, 0x1002, tp, 0) != 0 {
        _Exit(127);
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        asm!("msr tpidr_el0, {}", in(reg) tp + crate::arch::RECORD_BYTES,
             options(nostack, preserves_flags));
    }
    unsafe {
        reset_thread_after_fork_or_start();
    }
}

type Main = unsafe extern "C" fn(c_int, *mut *mut c_char, *mut *mut c_char) -> c_int;
// Conventional ELF crt fallback entries. They intentionally do nothing: the
// supplied program or crti/crtn fragments may override each weak definition.
// Separate storage preserves the actual C-visible address relation.
core::arch::global_asm!(
    ".pushsection .text.velc_weak_init,\"ax\",@progbits",
    ".weak _init",
    ".type _init,@function",
    "_init: ret",
    ".size _init,.-_init",
    ".popsection",
    ".pushsection .text.velc_weak_fini,\"ax\",@progbits",
    ".weak _fini",
    ".type _fini,@function",
    "_fini: ret",
    ".size _fini,.-_fini",
    ".popsection",
);

static mut LEGACY_INIT: Option<Hook> = None;
static mut LEGACY_FINI: Option<Hook> = None;

// Weak hidden static defaults. The existing CRT and interpreter install
// their original strong hooks. No undefined weak lifecycle names reach DT_SYMTAB.
core::arch::global_asm!(
    ".pushsection .text.__velc_legacy_start_defaults,\"ax\",@progbits",
    ".weak __velc_loader_start",
    ".hidden __velc_loader_start",
    ".type __velc_loader_start,@function",
    "__velc_loader_start:",
    "ret",
    ".size __velc_loader_start,.-__velc_loader_start",
    ".weak __velc_init_optional",
    ".hidden __velc_init_optional",
    ".type __velc_init_optional,@function",
    "__velc_init_optional:",
    #[cfg(target_arch = "x86_64")]
    "jmp __velc_legacy_init",
    #[cfg(target_arch = "aarch64")]
    "b __velc_legacy_init",
    ".size __velc_init_optional,.-__velc_init_optional",
    ".weak __velc_fini_optional",
    ".hidden __velc_fini_optional",
    ".type __velc_fini_optional,@function",
    "__velc_fini_optional:",
    #[cfg(target_arch = "x86_64")]
    "jmp __velc_legacy_fini",
    #[cfg(target_arch = "aarch64")]
    "b __velc_legacy_fini",
    ".size __velc_fini_optional,.-__velc_fini_optional",
    ".hidden __velc_legacy_init",
    ".hidden __velc_legacy_fini",
    ".popsection"
);
unsafe extern "C" {
    fn __velc_loader_start(main: Option<Main>, argc: c_int, argv: *mut *mut c_char);
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_legacy_init() {
    if let Some(hook) = unsafe { LEGACY_INIT } {
        unsafe { hook() };
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_legacy_fini() {
    if let Some(hook) = unsafe { LEGACY_FINI } {
        unsafe { hook() };
    }
}

/// Linux/x86-64 musl CRT startup ABI.
///
/// # Safety
/// Only the original native CRT may call this, once. A valid C entry,
/// Linux argc/argv, and its mapped terminated environment/auxv follow
/// the SysV startup ABI. For original crt1/Scrt1, init/fini are the
/// corresponding weak ELF _init/_fini values.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __libc_start_main(
    main: Option<Main>,
    argc: c_int,
    argv: *mut *mut c_char,
    init: Option<Hook>,
    fini: Option<Hook>,
    _ldso: Option<Hook>,
) -> ! {
    // In an owned interpreter this validated path does not return, even
    // on error. Static execution is the only path with the weak return.
    unsafe { __velc_loader_start(main, argc, argv) };
    let Some(main) = main else { _Exit(127) };
    let Some(env_offset) = checks::legacy_argv_offset(argc, argv.addr()) else {
        _Exit(127);
    };
    if unsafe { !AUXV.is_null() || !argv.add(env_offset - 1).read().is_null() } {
        _Exit(127)
    }
    let envp = unsafe { argv.add(env_offset) };
    unsafe {
        LEGACY_INIT = init;
        LEGACY_FINI = fini;
        setup_context_from_args(argv, envp, 0, false, false, true);
        invoke_main(main, argc, argv, envp)
    }
}

/// Linux kernel/ELF assembly entry.
///
/// # Safety
/// The stack must be the mapped, writable initial Linux process stack with
/// argc, argv, environment and validated kernel auxv. Called once from _start.
/// This must be static native Linux x86-64 ET_EXEC, with the designated crt1.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_start(stack: *mut usize, main: Main) -> ! {
    unsafe { start(stack, 0, false, main) }
}

/// # Safety
/// Called from the designated rcrt1 text only after the image has been
/// relocated and sealed. The stack preconditions match the ET_EXEC entry.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_start_pie(stack: *mut usize, base: usize, main: Main) -> ! {
    if base == 0 {
        _Exit(127);
    }
    unsafe { start(stack, base, false, main) }
}

/// # Safety
/// The interpreter has already accepted and eagerly relocated one native
/// PIE. Its entry must preserve the initial kernel stack and image bias.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_start_loaded(stack: *mut usize, base: usize, main: Main) -> ! {
    if base == 0 {
        _Exit(127);
    }
    unsafe { start(stack, base, true, main) }
}

// One real initial thread, even when native startup needs file I/O before the
// application's entry. The early record starts with zeroed program TLS. No
// application code runs until relocations finish and the original image is copied.
static mut EARLY_STACK: usize = 0;
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn __velc_early_thread(stack: *mut usize, bias: usize) {
    if bias == 0 || unsafe { EARLY_STACK } != 0 {
        _Exit(127)
    }
    unsafe { setup_context(stack, bias, true, false, false) };
    unsafe { EARLY_STACK = stack.addr() };
}
unsafe fn setup_context(
    stack: *mut usize,
    bias: usize,
    loaded: bool,
    reuse: bool,
    initialize: bool,
) -> (c_int, *mut *mut c_char, *mut *mut c_char) {
    let argc = unsafe { stack.read() };
    let Some(env_offset) = checks::argc_offset(argc) else {
        _Exit(127)
    };
    let argv = unsafe { stack.add(1) }.cast::<*mut c_char>();
    let envp = unsafe { argv.add(env_offset) };
    unsafe { setup_context_from_args(argv, envp, bias, loaded, reuse, initialize) };
    (argc as c_int, argv, envp)
}
// Set before any program code runs and constant afterwards.
static mut SECURE: bool = false;
/// Privileged programs start with descriptors 0 to 2 open, as in musl.
unsafe fn enter_secure() {
    #[repr(C)]
    struct Poll {
        fd: c_int,
        events: i16,
        revents: i16,
    }
    const INVALID: i16 = 0x20;
    let mut set = [0, 1, 2].map(|fd| Poll {
        fd,
        events: 0,
        revents: 0,
    });
    if failed(syscall3(7, (&raw mut set) as usize, set.len(), 0)) {
        __stack_chk_fail();
    }
    // SAFETY: the kernel filled the live local array.
    for entry in unsafe { (&raw const set).read_volatile() } {
        let path = c"/dev/null".as_ptr() as usize;
        if entry.revents & INVALID != 0 && failed(syscall3(2, path, 2, 0)) {
            __stack_chk_fail();
        }
    }
    unsafe { SECURE = true };
}
unsafe fn setup_context_from_args(
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
    bias: usize,
    loaded: bool,
    reuse: bool,
    initialize: bool,
) {
    // The initial Linux stack supplies the two finite, terminated views.
    // Their provenance, mapping and immutability during the scan are trusted.
    let count = unsafe { initial::environment_words(envp, Ghost::assume_new()) };
    let auxv = unsafe { envp.add(count) }.cast::<usize>();
    let fields = unsafe { initial::startup(auxv, Ghost::assume_new()) };
    unsafe {
        // Refuse malformed startup metadata. x86-64 also refuses secure
        // execution, whose policies have been checked on AArch64 only.
        let secure = checks::privileged_image(&fields);
        if !checks::phdr_shape(
            fields.phdr,
            fields.phnum,
            fields.phent,
            secure && cfg!(target_arch = "x86_64"),
        ) {
            _Exit(127);
        }
        if !reuse {
            init_tls(
                ptr::with_exposed_provenance(fields.phdr),
                fields.phnum,
                ptr::with_exposed_provenance(fields.random),
                bias,
                loaded,
                initialize,
            );
        }
        AUXV = auxv;
        __environ = envp;
        if !reuse {
            program_name::initialize(argv.read(), auxv);
        }
        if secure {
            enter_secure();
        }
    }
}
unsafe fn start(stack: *mut usize, bias: usize, loaded: bool, main: Main) -> ! {
    let early = unsafe { EARLY_STACK };
    let Some(reuse) =
        checks::context_reuse(early, stack.addr(), unsafe { IMAGE_BASE }, bias, loaded)
    else {
        _Exit(127)
    };
    let (argc, argv, envp) = unsafe { setup_context(stack, bias, loaded, reuse, true) };
    unsafe {
        if reuse {
            let Some(template) = TLS_TEMPLATE else {
                _Exit(127)
            };
            if template.present && template.initialized != 0 {
                let tp = current_tp();
                let image = tp.add(checks::DTV_IMAGE).cast::<usize>().read();
                #[cfg(target_arch = "aarch64")]
                use crate::tls_above::refresh_window;
                #[cfg(target_arch = "x86_64")]
                use checks::refresh_window;
                if !refresh_window(
                    template.source,
                    image,
                    tp.addr(),
                    template.offset,
                    template.initialized,
                    template.bytes,
                ) {
                    _Exit(127);
                }
                copy_template(template.source, image, template.initialized);
            }
        }
        EARLY_STACK = 0;
        invoke_main(main, argc, argv, envp)
    }
}
unsafe fn invoke_main(
    main: Main,
    argc: c_int,
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
) -> ! {
    unsafe {
        __velc_init_optional();
        let mut init = &raw const __init_array_start;
        while init.addr() < (&raw const __init_array_end).addr() {
            (init.read())();
            init = init.wrapping_add(1);
        }
        exit(main(argc, argv, envp))
    }
}

// Linux >= 2.6.27 pipe2 with the same old-kernel fallback as musl.
const O_CLOEXEC: c_int = 0o2000000;
const O_NONBLOCK: c_int = 0o4000;
/// # Safety
/// fd must be valid for exclusive writes of two c_int values.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pipe2(fd: *mut c_int, flags: c_int) -> c_int {
    if flags == 0 {
        return unsafe { pipe(fd) };
    }
    let r = syscall3(293, fd as usize, flags as usize, 0);
    if r != 0usize.wrapping_sub(ENOSYS as usize) {
        return wrap(r) as c_int;
    }
    if flags & !(O_CLOEXEC | O_NONBLOCK) != 0 {
        return wrap(0usize.wrapping_sub(EINVAL)) as c_int;
    }
    let result = unsafe { pipe(fd) };
    if result == 0 {
        for i in 0..2 {
            let d = unsafe { fd.add(i).read() } as usize;
            if flags & O_CLOEXEC != 0 {
                let _ = syscall3(72, d, 2, 1);
            }
            if flags & O_NONBLOCK != 0 {
                let _ = syscall3(72, d, 4, O_NONBLOCK as usize);
            }
        }
    }
    result
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".text",
    ".hidden __velc_start",
    ".hidden __velc_start_pie",
    ".hidden __velc_start_loaded",
    ".hidden __velc_early_thread",
    ".hidden __lseek",
    ".weak lseek",
    ".set lseek, __lseek",
    ".weak __stack_chk_fail_local",
    ".hidden __stack_chk_fail_local",
    ".set __stack_chk_fail_local, __stack_chk_fail",
    ".weak getauxval",
    ".set getauxval, __getauxval",
    ".weak environ",
    ".set environ, __environ",
    ".weak ___environ",
    ".set ___environ, __environ",
    ".weak _environ",
    ".set _environ, __environ",
);

// Preserve the varargs register ABI using tiny assembly adapters. An absent
// optional mode is never read by Rust logic or passed to Linux.
#[cfg(all(not(test), target_arch = "x86_64"))]
core::arch::global_asm!(
    ".text",
    ".globl open",
    ".type open,@function",
    "open:",
    "test esi, 0x40",
    "jnz 2f",
    "mov eax, esi",
    "and eax, 0x410000",
    "cmp eax, 0x410000",
    "je 2f",
    "xor edx, edx",
    "2: jmp __velc_open",
    ".size open, .-open",
    ".globl openat",
    ".type openat,@function",
    "openat:",
    "test edx, 0x40",
    "jnz 3f",
    "mov eax, edx",
    "and eax, 0x410000",
    "cmp eax, 0x410000",
    "je 3f",
    "xor ecx, ecx",
    "3: jmp __velc_openat",
    ".size openat, .-openat",
    ".hidden __velc_open",
    ".hidden __velc_openat",
);

// Preserve the varargs register ABI using tiny assembly adapters. An absent
// optional mode is never read by Rust logic or passed to Linux.
#[cfg(all(not(test), target_arch = "aarch64"))]
core::arch::global_asm!(
    ".text",
    ".section .text.open,\"ax\",%progbits",
    ".globl open",
    ".type open,@function",
    "open:",
    "tbnz w1, #6, 2f",
    // O_TMPFILE is __O_TMPFILE | O_DIRECTORY; both bits must be present.
    "mov w9, #0x4000",
    "movk w9, #0x40, lsl #16",
    "bics wzr, w9, w1",
    "csel w2, w2, wzr, eq",
    "2: b __velc_open",
    ".size open, .-open",
    ".section .text.openat,\"ax\",%progbits",
    ".globl openat",
    ".type openat,@function",
    "openat:",
    "tbnz w2, #6, 2f",
    // O_TMPFILE is __O_TMPFILE | O_DIRECTORY; both bits must be present.
    "mov w9, #0x4000",
    "movk w9, #0x40, lsl #16",
    "bics wzr, w9, w2",
    "csel w3, w3, wzr, eq",
    "2: b __velc_openat",
    ".size openat, .-openat",
    ".hidden __velc_open",
    ".hidden __velc_openat",
);

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_open(path: *const c_char, flags: c_int, mode: u32) -> c_int {
    let call = checks::open_args(None, path as usize, flags, mode);
    opened(point(call.nr, call.a, call.b, call.c, 0, 0, 0), flags)
}
fn opened(r: usize, flags: c_int) -> c_int {
    if !failed(r) && flags & O_CLOEXEC != 0 {
        let _ = syscall3(72, r, 2, 1);
    }
    wrap(r) as c_int
}
#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn __velc_openat(dir: c_int, path: *const c_char, flags: c_int, mode: u32) -> c_int {
    let call = checks::open_args(Some(dir), path as usize, flags, mode);
    wrap(point(call.nr, call.a, call.b, call.c, call.d, 0, 0)) as c_int
}

type CxaHook = unsafe extern "C" fn(*mut c_void);

#[derive(Clone, Copy)]
struct ExitEntry {
    plain: Option<Hook>,
    cxa: Option<CxaHook>,
    arg: *mut c_void,
}

impl ExitEntry {
    const EMPTY: Self = Self {
        plain: None,
        cxa: None,
        arg: ptr::null_mut(),
    };
}

#[repr(C)]
struct ExitBlock {
    prev: *mut ExitBlock,
    len: usize,
    entries: [ExitEntry; hooks::CAPACITY],
}
const _: () = assert!(size_of::<ExitEntry>() == hooks::ENTRY_SIZE);
const _: () = assert!(core::mem::offset_of!(ExitBlock, entries) == hooks::ENTRIES_OFFSET);
const _: () = assert!(size_of::<ExitBlock>() == hooks::BLOCK_SIZE);
static mut EXIT_BUILTIN: ExitBlock = ExitBlock {
    prev: ptr::null_mut(),
    len: 0,
    entries: [ExitEntry::EMPTY; hooks::CAPACITY],
};
static mut EXIT_HEAD: *mut ExitBlock = ptr::null_mut();
static mut EXIT_PHASE: Phase = Phase::Collecting;

// 0 unlocked, 1 privately owned, 2 owned with possible waiters. Park only
// after publishing contention, and wake on release of state 2. This gate
// protects all registry pointers, initialized slots, lengths and phase changes.
// No user callback runs under it. Linux futex ownership/liveness is trusted.
core::arch::global_asm!(".hidden __velc_exit_registry_state");
#[unsafe(export_name = "__velc_exit_registry_state")]
static EXIT_GATE: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
#[inline(always)]
fn exit_gate_enter() {
    if EXIT_GATE
        .compare_exchange(0, 1, Access::Acquire, Access::Relaxed)
        .is_ok()
    {
        return;
    }
    loop {
        if EXIT_GATE.swap(2, Access::Acquire) == 0 {
            return;
        }
        let _ = syscall6(
            202,
            (&raw const EXIT_GATE).expose_provenance(),
            128,
            2,
            0,
            0,
            0,
        );
    }
}
#[inline(always)]
fn exit_gate_leave() {
    if hooks::wake_exit_waiter(EXIT_GATE.swap(0, Access::Release)) {
        let _ = syscall6(
            202,
            (&raw const EXIT_GATE).expose_provenance(),
            129,
            1,
            0,
            0,
            0,
        );
    }
}
struct ExitGuard;
impl ExitGuard {
    #[inline(always)]
    fn take() -> Self {
        exit_gate_enter();
        Self
    }
}
impl Drop for ExitGuard {
    #[inline(always)]
    fn drop(&mut self) {
        exit_gate_leave();
    }
}
#[unsafe(no_mangle)]
extern "C" fn __velc_exit_fork_gate(before: bool) {
    if before {
        exit_gate_enter()
    } else {
        exit_gate_leave()
    }
}
core::arch::global_asm!(".hidden __velc_exit_fork_gate");

static mut QUICK_ENTRIES: [Option<Hook>; 32] = [None; 32];
static mut QUICK_COUNT: usize = 0;
/// # Safety
/// The caller supplies a live C no-argument function through quick termination.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn at_quick_exit(callback: Hook) -> c_int {
    let _guard = ExitGuard::take();
    unsafe {
        let Some(i) = hooks::quick_push(QUICK_COUNT) else {
            return -1;
        };
        (&raw mut QUICK_ENTRIES)
            .cast::<Option<Hook>>()
            .add(i)
            .write(Some(callback));
        QUICK_COUNT = i + 1;
    }
    0
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn quick_exit(status: c_int) -> ! {
    loop {
        let guard = ExitGuard::take();
        let next = unsafe {
            let Some(i) = hooks::quick_pop(QUICK_COUNT) else {
                _Exit(status)
            };
            let entry = (&raw const QUICK_ENTRIES)
                .cast::<Option<Hook>>()
                .add(i)
                .read();
            QUICK_COUNT = i;
            entry
        };
        drop(guard);
        let Some(f) = next else { __stack_chk_fail() };
        unsafe {
            f();
        }
    }
}

/// # Safety
/// callback must remain callable without arguments through process termination.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn atexit(callback: Hook) -> c_int {
    register_exit(ExitEntry {
        plain: Some(callback),
        ..ExitEntry::EMPTY
    })
}

/// # Safety
/// callback must remain callable with arg through process termination.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __cxa_atexit(
    callback: CxaHook,
    arg: *mut c_void,
    _dso: *mut c_void,
) -> c_int {
    register_exit(ExitEntry {
        cxa: Some(callback),
        arg,
        ..ExitEntry::EMPTY
    })
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __cxa_finalize(_dso: *mut c_void) {
    // Matches musl's no-op entry point; callbacks drain in exit().
}

// Registry mutations and drain choices are serialized. These are not
// async-signal-safe; arbitrary user callback behavior is outside the contract.
fn register_exit(entry: ExitEntry) -> c_int {
    let _guard = ExitGuard::take();
    unsafe {
        let old_head = EXIT_HEAD;
        let len = if old_head.is_null() {
            None
        } else {
            Some((*old_head).len)
        };
        let (target, slot) = match hooks::register(EXIT_PHASE, len) {
            Register::Reject => return -1,
            Register::Corrupt => __stack_chk_fail(),
            Register::First => {
                let first = &raw mut EXIT_BUILTIN;
                // No previously published callbacks exist in this block.
                (&raw mut (*first).len).write(0);
                (&raw mut (*first).prev).write(ptr::null_mut());
                (first, hooks::first_slot())
            }
            Register::Grow => {
                let n = size_of::<ExitBlock>();
                let raw = syscall6(9, 0, n, 3, 0x22, usize::MAX, 0);
                if failed(raw) || raw == 0 {
                    if failed(raw) {
                        let _ = wrap(raw);
                    }
                    return -1;
                }
                let next = ptr::with_exposed_provenance_mut::<ExitBlock>(raw);
                (&raw mut (*next).prev).write(old_head);
                (&raw mut (*next).len).write(0);
                (next, hooks::first_slot())
            }
            Register::Put(slot) => (old_head, slot),
        };
        (&raw mut (*target).entries)
            .cast::<ExitEntry>()
            .add(slot.index)
            .write(entry);
        // Publication happens only after the corresponding slot is initialized.
        (*target).len = slot.new_len;
        EXIT_HEAD = target;
        0
    }
}

unsafe fn run_exit_hooks() {
    unsafe {
        let initial = ExitGuard::take();
        let Some(next) = hooks::begin(EXIT_PHASE) else {
            __stack_chk_fail()
        };
        EXIT_PHASE = next;
        drop(initial);
        loop {
            let guard = ExitGuard::take();
            let block = EXIT_HEAD;
            let len = if block.is_null() {
                None
            } else {
                Some((*block).len)
            };
            match hooks::drain(EXIT_PHASE, len) {
                Drain::Done(next) => {
                    EXIT_PHASE = next;
                    break;
                }
                Drain::Corrupt => __stack_chk_fail(),
                Drain::Drop => {
                    EXIT_HEAD = (*block).prev;
                    if block != &raw mut EXIT_BUILTIN {
                        let _ = syscall3(11, block as usize, size_of::<ExitBlock>(), 0);
                    }
                }
                Drain::Invoke(slot) => {
                    let entry = (&raw const (*block).entries)
                        .cast::<ExitEntry>()
                        .add(slot.index)
                        .read();
                    // Commit the pop before entering arbitrary C callback code.
                    // A legal callback may register again and reuse this slot
                    // or move the global head; no prior block is reused afterward.
                    (*block).len = slot.new_len;
                    drop(guard);
                    if let Some(f) = entry.plain {
                        f();
                    } else if let Some(f) = entry.cxa {
                        f(entry.arg);
                    }
                }
            }
        }
    }
}

// The static loader has one image. These values become read-only after
// __velc_start publishes them and before any constructors or user code run.
static mut IMAGE_BASE: usize = 0;
static mut IMAGE_PHDR: *const Phdr = ptr::null();
static mut IMAGE_COUNT: usize = 0;

#[repr(C)]
pub struct PhdrInfo {
    address: usize,
    name: *const c_char,
    phdr: *const Phdr,
    count: u16,
    additions: u64,
    removals: u64,
    tls_module: usize,
    tls_data: *mut u8,
}

const _: () = {
    assert!(size_of::<PhdrInfo>() == 64);
    assert!(core::mem::offset_of!(PhdrInfo, count) == 24);
    assert!(core::mem::offset_of!(PhdrInfo, additions) == 32);
    assert!(core::mem::offset_of!(PhdrInfo, tls_data) == 56);
};

/// # Safety
/// Caller supplies a valid callback, and any arguments or pointed-to data must
/// satisfy that callback's own C contract. The info object is callback-scoped.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_iterate_static(
    callback: unsafe extern "C" fn(*mut PhdrInfo, usize, *mut c_void) -> c_int,
    opaque: *mut c_void,
) -> c_int {
    let (phdr, count, tls) = unsafe {
        (
            IMAGE_PHDR,
            IMAGE_COUNT,
            if current_tp().add(304).cast::<usize>().read() == 0 {
                ptr::null_mut()
            } else {
                current_tp().add(checks::DTV_IMAGE).cast::<*mut u8>().read()
            },
        )
    };
    let Some((count, tls_module)) = checks::describe_static(count, tls.addr()) else {
        // No published native executable, unlike the accepted startup path.
        return -1;
    };
    let mut info = PhdrInfo {
        address: unsafe { IMAGE_BASE },
        name: c"/proc/self/exe".as_ptr(),
        phdr,
        count,
        additions: 0,
        removals: 0,
        tls_module,
        tls_data: tls,
    };
    unsafe { callback(&mut info, size_of::<PhdrInfo>(), opaque) }
}

/// The static executable runtime loads no dynamic modules and publishes no
/// dynamic symbol table. Matching musl's static API: no match, no info writes.
/// A future dynamic implementation must resolve against its own module list.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __velc_static_dladdr(_addr: *const c_void, _info: *mut c_void) -> c_int {
    0
}

core::arch::global_asm!(
    ".hidden __velc_iterate_static",
    ".hidden __velc_static_dladdr",
    ".weak dl_iterate_phdr",
    ".weak dladdr",
    ".set dl_iterate_phdr, __velc_iterate_static",
    ".set dladdr, __velc_static_dladdr"
);

/// # Safety
/// The name and the live environ vector must contain stable, terminated C
/// strings. As in C, replacement of environ must be serialized with lookup.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn getenv(name: *const c_char) -> *mut c_char {
    unsafe {
        crate::environment::search(
            name.cast(),
            __environ.cast(),
            Ghost::assume_new(),
            Ghost::assume_new(),
        )
        .cast()
    }
}

/// # Safety
/// Same C contract as getenv. Startup decides whether the process runs with
/// AT_SECURE or changed credentials.
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.secure_getenv")]
pub unsafe extern "C" fn secure_getenv(name: *const c_char) -> *mut c_char {
    if unsafe { SECURE } {
        return ptr::null_mut();
    }
    unsafe { getenv(name) }
}
