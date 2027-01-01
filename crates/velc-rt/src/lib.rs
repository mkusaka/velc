#![deny(unsafe_op_in_unsafe_fn)]

// Linux x86-64 native, static ET_EXEC only. This module must not be loaded into
// another libc's process: its errno slot and TLS initialization are velc-owned.
use crate::exit_plan::{self as hooks, Drain, Phase, Register};
use crate::startup_checks::{self as checks, PhdrKind};
use core::arch::asm;
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
use velc_base::auxv::{self as initial, AUXV, SECURE};
use velc_base::environment::__environ;
use velc_base::plain::{O_CLOEXEC, closed, opened};
use velc_base::program_name;
use velc_base::raw::{current_tp, failed, syscall3, syscall6, wrap};
use velc_lock::{
    alone::{Alone, Raw, Settled},
    threads, vm,
};

use velc_thread::process::{EXIT_GATE, run_exit_hooks};
use vstd::prelude::verus;

const EBUSY: usize = 16;
const EINVAL: usize = 22;
const ENOSYS: c_int = 38;
const EOPNOTSUPP: usize = 95;

/// # Safety
/// Arguments must meet the operation's memory contract. Cancellation may abandon this frame.
#[inline(always)]
unsafe fn point(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the caller of the public entry owns every buffer named here.
    unsafe { velc_thread::cancel::syscall_cp(n, a, b, c, d, e, f) }
}

/// # Safety
/// If the kernel reads bytes from fd, buf must be valid for exclusive writes of len bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn read(fd: c_int, buf: *mut c_void, len: usize) -> isize {
    // SAFETY: read can write len bytes to the caller's exclusive buffer.
    wrap(unsafe { point(0, fd as usize, buf as usize, len, 0, 0, 0) })
}

/// # Safety
/// buf must be readable by the kernel for len bytes when fd accepts the write.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn write(fd: c_int, buf: *const c_void, len: usize) -> isize {
    // SAFETY: write can read len bytes from the caller's buffer.
    wrap(unsafe { point(1, fd as usize, buf as usize, len, 0, 0, 0) })
}

/// # Safety
/// If the kernel reads bytes from fd, buf must be valid for exclusive writes of len bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pread(fd: c_int, buf: *mut c_void, len: usize, offset: i64) -> isize {
    // SAFETY: pread can write len bytes to the caller's exclusive buffer.
    wrap(unsafe { point(17, fd as usize, buf as usize, len, offset as usize, 0, 0) })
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
    // SAFETY: pwritev2 reads one live iovec and the caller's len readable bytes.
    let r = unsafe {
        point(
            328,
            fd as usize,
            part.as_ptr() as usize,
            1,
            at as usize,
            (at >> 32) as usize,
            NO_APPEND,
        )
    };
    let refused = 0usize.wrapping_sub(EOPNOTSUPP);
    if r != refused && r != 0usize.wrapping_sub(ENOSYS as usize) {
        return wrap(r);
    }
    // An old kernel would append.
    // SAFETY: F_GETFL uses no user memory.
    let flags = unsafe { syscall3(72, fd as usize, 3, 0) };
    if failed(flags) || flags & 0x400 != 0 {
        return wrap(refused);
    }
    // SAFETY: pwrite reads the same caller-supplied buffer as pwritev2.
    wrap(unsafe { point(18, fd as usize, buf as usize, len, at as usize, 0, 0) })
}

/// # Safety
/// Must run after velc initialized the static process runtime.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn close(fd: c_int) -> c_int {
    // Pending asynchronous operations on the descriptor are canceled first.
    #[cfg(not(test))]
    // SAFETY: async-signal-safe; it returns the descriptor unchanged.
    let fd = unsafe { __velc_aio_close(fd) };
    // SAFETY: close takes only the descriptor.
    closed(unsafe { point(3, fd as usize, 0, 0, 0, 0, 0) })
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

#[cfg_attr(not(test), unsafe(export_name = "__lseek"))]
pub extern "C" fn lseek(fd: c_int, offset: i64, whence: c_int) -> i64 {
    // SAFETY: lseek takes only scalar arguments.
    wrap(unsafe { syscall3(8, fd as usize, offset as usize, whence as usize) }) as i64
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getpid() -> c_int {
    // SAFETY: getpid uses no user memory.
    checks::pid_word(unsafe { syscall3(39, 0, 0, 0) })
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn getppid() -> c_int {
    // SAFETY: getppid uses no user memory.
    checks::pid_word(unsafe { syscall3(110, 0, 0, 0) })
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn dup(fd: c_int) -> c_int {
    // SAFETY: dup takes only the descriptor.
    wrap(unsafe { syscall3(32, fd as usize, 0, 0) }) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn dup2(fd: c_int, dest: c_int) -> c_int {
    // SAFETY: dup2 takes only descriptor numbers.
    let mut r = unsafe { syscall3(33, fd as usize, dest as usize, 0) };
    while r == 0usize.wrapping_sub(EBUSY) {
        // SAFETY: the retry uses the same two descriptor numbers.
        r = unsafe { syscall3(33, fd as usize, dest as usize, 0) };
    }
    wrap(r) as c_int
}

/// # Safety
/// pathname must be a readable NUL-terminated string if used by the kernel.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn unlinkat(dirfd: c_int, pathname: *const c_char, flags: c_int) -> c_int {
    // SAFETY: unlinkat reads only the caller's terminated pathname.
    wrap(unsafe { syscall3(263, dirfd as usize, pathname as usize, flags as usize) }) as c_int
}

/// # Safety
/// pathname must be a readable NUL-terminated string if used by the kernel.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn unlink(pathname: *const c_char) -> c_int {
    // SAFETY: unlink reads only the caller's terminated pathname.
    wrap(unsafe { syscall3(87, pathname as usize, 0, 0) }) as c_int
}

/// # Safety
/// fd must be valid for exclusive writes of two c_int values.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pipe(fd: *mut c_int) -> c_int {
    // SAFETY: pipe writes two integers to the caller's exclusive array.
    wrap(unsafe { syscall3(22, fd as usize, 0, 0) }) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fsync(fd: c_int) -> c_int {
    // SAFETY: fsync takes only the descriptor; no resource is held across cancellation.
    wrap(unsafe { point(74, fd as usize, 0, 0, 0, 0, 0) }) as c_int
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn _Exit(status: c_int) -> ! {
    let (group, thread, word) = hooks::exit_requests(status);
    // SAFETY: exit_group takes only the status.
    let _ = unsafe { syscall3(group, word, 0, 0) };
    loop {
        // SAFETY: exit takes only the status.
        let _ = unsafe { syscall3(thread, word, 0, 0) };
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

#[cfg_attr(not(test), unsafe(no_mangle))]
pub static mut __stack_chk_guard: usize = 0;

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
            // SAFETY: pause takes no arguments.
            let _ = unsafe { syscall3(34, 0, 0, 0) };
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
static TLS_TEMPLATE: Settled<Option<Template>> = Settled::new(None);

#[path = "loaded.rs"]
mod loaded;

#[unsafe(no_mangle)]
extern "C" fn __velc_initial_auxv() -> *const usize {
    // It is initialized before calling C main and never changed afterwards;
    // unlike environ, this always denotes the original initial vector.
    AUXV.get().0
}

core::arch::global_asm!(
    ".hidden __velc_cancel_lease_fork_child",
    ".hidden __velc_initial_auxv",
    ".hidden __velc_thread_allocate",
    ".hidden __velc_tsd_slots",
    ".hidden __velc_after_fork"
);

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
unsafe fn populate(template: &Template, permanent: bool) -> usize {
    // SAFETY: anonymous mmap requests fresh pages without replacing any mapping.
    let map = unsafe { syscall6(9, 0, template.envelope, 3, 0x22, usize::MAX, 0) };
    if failed(map) || map == 0 {
        return 0;
    }
    let record = unsafe { populate_at(map, template, permanent) };
    if record == 0 {
        // SAFETY: the new mapping was not handed to a thread.
        let _ = unsafe { syscall3(11, map, template.envelope, 0) };
    }
    record
}

// Only the interpreter publishes a table of startup modules. The static
// executable's own PT_TLS is copied separately, even without the interpreter.
core::arch::global_asm!(
    ".pushsection .text.__velc_startup_images_default,\"ax\",@progbits",
    ".weak __velc_startup_images",
    ".hidden __velc_startup_images, __velc_ld_startup_images",
    ".type __velc_startup_images,@function",
    "__velc_startup_images:",
    #[cfg(target_arch = "x86_64")]
    "xor eax,eax",
    #[cfg(target_arch = "aarch64")]
    "mov x0,#0",
    "ret",
    ".size __velc_startup_images,.-__velc_startup_images",
    ".popsection",
);
unsafe extern "C" {
    fn __velc_startup_images(record: usize) -> usize;
}

/// Populate exclusive zeroed storage of at least `template.envelope` bytes.
/// No storage is released here, including on failure.
#[inline(never)]
unsafe fn populate_at(map: usize, template: &Template, permanent: bool) -> usize {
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
        head: p.head,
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
    let Some(r) = created else { return 0 };
    let tp = ptr::with_exposed_provenance_mut::<u8>(r.tp);
    if template.initialized != 0 {
        unsafe { copy_template(template.source, r.image, template.initialized) }
    }
    let first = unsafe { __velc_startup_images(r.tp) };
    unsafe {
        tp.cast::<usize>().write(r.tp);
        // As in musl, a count and the first image. The words of a static
        // program are the slots of loaded modules in a dynamic one.
        if first == 0 {
            tp.add(8).cast::<usize>().write(r.dtv);
        } else {
            let vector = tp.add(200).cast::<usize>();
            vector.write(1);
            vector.add(1).write(first);
            tp.add(8).cast::<usize>().write(vector.expose_provenance());
        }
        tp.add(16).cast::<usize>().write(r.tp);
        tp.add(24).cast::<usize>().write(r.tp);
        tp.add(checks::CANARY_OFFSET)
            .cast::<usize>()
            .write(template.canary);
        tp.add(56).cast::<i32>().write(2);
        super::cancel_state::CancelState::initialize_at(tp);
        tp.add(128).cast::<usize>().write(r.keys);
        // Placement already bounded and aligned the robust-list head.
        ptr::with_exposed_provenance_mut::<usize>(r.head).write(r.head);
        tp.add(checks::DTV_OFFSET)
            .cast::<usize>()
            .write(usize::from(template.present));
        tp.add(checks::DTV_IMAGE)
            .cast::<usize>()
            .write(if template.present { r.image } else { 0 });
        let (reap_base, reap_len) = checks::record_mapping(map, template.envelope, permanent);
        tp.add(216).cast::<usize>().write(reap_base);
        tp.add(224).cast::<usize>().write(reap_len);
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
    let Some(template) = TLS_TEMPLATE.get() else {
        return 0;
    };
    let Some(whole) = room.checked_add(template.envelope) else {
        return 0;
    };
    // Private, anonymous and, for a stack, MAP_STACK.
    let flags = if room == 0 { 0x22 } else { 0x20022 };
    // SAFETY: neither flag combination replaces existing pages or reads a buffer.
    let map = unsafe { syscall6(9, 0, whole, 3, flags, usize::MAX, 0) };
    if failed(map) || map == 0 {
        return 0;
    }
    // SAFETY: guard covers only reserved pages at the start of this fresh stack.
    if guard != 0 && unsafe { syscall3(10, map, guard, 0) } != 0 {
        // SAFETY: the stack and record have not been handed to a thread.
        let _ = unsafe { syscall3(11, map, whole, 0) };
        return 0;
    }
    let record = unsafe { populate_at(map + room, &template, false) };
    if record == 0 {
        // SAFETY: neither the stack nor its record was handed to a thread.
        let _ = unsafe { syscall3(11, map, whole, 0) };
    }
    if record != 0 && !unsafe { __velc_tls_images(ptr::with_exposed_provenance_mut(record), true) }
    {
        // SAFETY: the unstarted thread's images are gone and its mapping is private.
        let _ = unsafe { syscall3(11, map, whole, 0) };
        return 0;
    }
    record
}

// Static TLS lives in the record mapping. Only the interpreter can publish
// additional images, including those from a later dlopen.
core::arch::global_asm!(
    ".pushsection .text.__velc_tls_images_default,\"ax\",@progbits",
    ".weak __velc_tls_images",
    ".hidden __velc_tls_images, __velc_ld_images",
    ".type __velc_tls_images,@function",
    "__velc_tls_images:",
    #[cfg(target_arch = "x86_64")]
    "mov eax,1",
    #[cfg(target_arch = "aarch64")]
    "mov w0,#1",
    "ret",
    ".size __velc_tls_images,.-__velc_tls_images",
    ".popsection",
);
unsafe extern "C" {
    fn __velc_tls_images(record: *mut u8, create: bool) -> bool;
}

// The record is not running yet or is ending with signals blocked. On an
// allocation failure release partial images before the caller unmaps it.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_images(record: *mut u8, create: bool) -> bool {
    if create && unsafe { loaded::dynamic_images(record) } {
        return true;
    }
    unsafe { loaded::drop_images(record) };
    !create
}

/// Undo `__velc_thread_allocate`, apart from the record, for a thread that
/// never ran.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_thread_abandon(record: usize) {
    unsafe { __velc_tls_images(ptr::with_exposed_provenance_mut(record), false) };
}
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
    loaded::after_fork();
    // SAFETY: a fork leaves one thread in the child, and this is the only claim there.
    unsafe { reset_thread_after_fork_or_start(&mut Alone::claim()) };
}

unsafe fn reset_thread_after_fork_or_start(alone: &mut Alone) {
    let tp = current_tp();
    let cell = unsafe { tp.add(checks::CLEARTID_OFFSET).cast::<i32>() };
    unsafe {
        cell.write(1);
    }
    // SAFETY: the word stays writable until this address is replaced or cleared, or the thread exits.
    let tid = unsafe { syscall3(218, cell.expose_provenance(), 0, 0) };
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
    // SAFETY: what is kept of the parent does not use the list any more, and is not counted.
    unsafe {
        vm::reset(alone);
        threads::reset(alone);
    }
}

use super::dynamic_tls as dynamic;
use core::sync::atomic::Ordering as Access;
core::arch::global_asm!(".hidden __velc_tls_drop");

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
    // SAFETY: the caller retired this TLS image; reclaim checked its mapping bounds.
    let _ = unsafe { syscall3(11, base, size, 0) };
}

// Called by a worker after TSD callbacks with all signals blocked,
// and before relinquishing the thread record or the worker stack.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tls_drop() {
    unsafe { __velc_tls_images(current_tp(), false) };
}

/// Give the thread data of the calling thread their first values again. The images
/// stay where they are.
///
/// # Safety
/// Nothing uses the thread data of this thread meanwhile.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tls_reset() {
    let tp = current_tp();
    if unsafe { loaded::reset_images(tp) } {
        return;
    }
    if let Some(template) = TLS_TEMPLATE.get()
        && template.present
    {
        unsafe {
            let image = tp.add(checks::DTV_IMAGE).cast::<usize>().read();
            reset_image(template.source, image, template.initialized, template.bytes);
        }
    }
}
core::arch::global_asm!(".hidden __velc_tls_reset");

/// # Safety
/// `image` has `memory` bytes that nothing else uses, and `source` has `files`, which
/// are not more.
unsafe fn reset_image(source: usize, image: usize, files: usize, memory: usize) {
    let to = ptr::with_exposed_provenance_mut::<u8>(image);
    unsafe {
        ptr::copy_nonoverlapping(ptr::with_exposed_provenance::<u8>(source), to, files);
        to.add(files).write_bytes(0, memory - files);
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __tls_get_addr(request: *const usize) -> *mut c_void {
    let tp = current_tp();
    let (id, offset) = unsafe { (request.read(), request.add(1).read()) };
    if let Some(address) = unsafe { loaded::address(id, offset) } {
        return ptr::with_exposed_provenance_mut(address);
    }
    // A static program has one module, whose size is zero if it has none.
    let address = checks::module_address(
        id,
        offset,
        unsafe { tp.add(checks::DTV_IMAGE).cast::<usize>().read() },
        unsafe { tp.add(304).cast::<usize>().read() },
    );
    ptr::with_exposed_provenance_mut(address)
}

#[repr(C, align(16))]
struct BuiltinTls([u8; checks::BUILTIN_TLS_BYTES]);

static mut BUILTIN_TLS: BuiltinTls = BuiltinTls([0; checks::BUILTIN_TLS_BYTES]);

#[inline(never)]
unsafe fn init_tls(
    alone: &mut Alone,
    phdr: *const Phdr,
    num: usize,
    random: *const usize,
    bias: usize,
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
        match checks::phdr_kind(ph.kind, ph.memsz, bias != 0) {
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
    let tp = if checks::builtin_tls_fits(total) {
        // SAFETY: this static CRT runs once before threads start; the ELF loader
        // provides exclusive writable zeroed storage, disjoint from PT_TLS.
        let base = unsafe { (&raw mut BUILTIN_TLS.0).expose_provenance() };
        unsafe { populate_at(base, &template, true) }
    } else {
        unsafe { populate(&template, true) }
    };
    if tp == 0 {
        _Exit(127);
    }
    TLS_TEMPLATE.set(alone, Some(template));
    unsafe { __stack_chk_guard = canary };
    IMAGE_BASE.set(alone, bias);
    IMAGE_PHDR.set(alone, Raw(phdr.cast_mut()));
    IMAGE_COUNT.set(alone, num);
    // All code before this point is audited to avoid loads from the record.
    unsafe {
        take_record(tp);
        reset_thread_after_fork_or_start(alone);
    }
}

/// Make this the record of the calling thread.
#[inline(always)]
unsafe fn take_record(record: usize) {
    // ARCH_SET_FS.
    #[cfg(target_arch = "x86_64")]
    // SAFETY: ARCH_SET_FS installs the caller's initialized, live thread record.
    if unsafe { syscall3(158, 0x1002, record, 0) } != 0 {
        _Exit(127);
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        asm!("msr tpidr_el0, {}", in(reg) record + crate::arch::RECORD_BYTES,
             options(nostack, preserves_flags));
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

static LEGACY_INIT: Settled<Option<Hook>> = Settled::new(None);
static LEGACY_FINI: Settled<Option<Hook>> = Settled::new(None);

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
    if let Some(hook) = LEGACY_INIT.get() {
        unsafe { hook() };
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_legacy_fini() {
    if let Some(hook) = LEGACY_FINI.get() {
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
    if !AUXV.get().0.is_null() || !unsafe { argv.add(env_offset - 1).read() }.is_null() {
        _Exit(127)
    }
    let envp = unsafe { argv.add(env_offset) };
    // SAFETY: the CRT calls this once and first.
    let mut alone = unsafe { Alone::claim() };
    LEGACY_INIT.set(&mut alone, init);
    LEGACY_FINI.set(&mut alone, fini);
    unsafe {
        setup_context_from_args(&mut alone, argv, envp, 0);
        invoke_main(alone, main, argc, argv, envp)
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
    unsafe { start(stack, 0, main) }
}

/// # Safety
/// Called from the designated rcrt1 text only after the image has been
/// relocated and sealed. The stack preconditions match the ET_EXEC entry.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_start_pie(stack: *mut usize, base: usize, main: Main) -> ! {
    if base == 0 {
        _Exit(127);
    }
    unsafe { start(stack, base, main) }
}

unsafe fn setup_context(
    alone: &mut Alone,
    stack: *mut usize,
    bias: usize,
) -> (c_int, *mut *mut c_char, *mut *mut c_char) {
    let argc = unsafe { stack.read() };
    let Some(env_offset) = checks::argc_offset(argc) else {
        _Exit(127)
    };
    let argv = unsafe { stack.add(1) }.cast::<*mut c_char>();
    let envp = unsafe { argv.add(env_offset) };
    unsafe { setup_context_from_args(alone, argv, envp, bias) };
    (argc as c_int, argv, envp)
}
/// Privileged programs start with descriptors 0 to 2 open, as in musl.
unsafe fn enter_secure(alone: &mut Alone) {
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
    // SAFETY: poll reads the descriptors and writes revents in this exclusive array.
    if failed(unsafe { syscall3(7, (&raw mut set) as usize, set.len(), 0) }) {
        __stack_chk_fail();
    }
    // SAFETY: the kernel filled the live local array.
    for entry in unsafe { (&raw const set).read_volatile() } {
        let path = c"/dev/null".as_ptr() as usize;
        // SAFETY: open reads the static, terminated /dev/null path.
        if entry.revents & INVALID != 0 && failed(unsafe { syscall3(2, path, 2, 0) }) {
            __stack_chk_fail();
        }
    }
    SECURE.set(alone, true);
}
unsafe fn setup_context_from_args(
    alone: &mut Alone,
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
    bias: usize,
) {
    // The initial Linux stack supplies the two finite, terminated views.
    // Their provenance, mapping and immutability during the scan are trusted.
    let count = unsafe { initial::environment_words(envp, initial::slots(envp)) };
    let auxv = unsafe { envp.add(count) }.cast::<usize>();
    let fields = unsafe { initial::startup(auxv, initial::pairs(auxv)) };
    unsafe {
        // Refuse malformed startup metadata.
        let secure = checks::privileged_image(&fields);
        if !checks::phdr_shape(fields.phdr, fields.phnum, fields.phent) {
            _Exit(127);
        }
        init_tls(
            alone,
            ptr::with_exposed_provenance(fields.phdr),
            fields.phnum,
            ptr::with_exposed_provenance(fields.random),
            bias,
        );
        AUXV.set(alone, Raw(auxv));
        __environ = envp;
        program_name::initialize(argv.read(), auxv);
        if secure {
            enter_secure(alone);
        }
    }
}
unsafe fn start(stack: *mut usize, bias: usize, main: Main) -> ! {
    unsafe {
        // The entry of the process: nothing else has run.
        let mut alone = Alone::claim();
        let (argc, argv, envp) = setup_context(&mut alone, stack, bias);
        invoke_main(alone, main, argc, argv, envp)
    }
}
/// The code of the program begins here, so the right ends.
unsafe fn invoke_main(
    alone: Alone,
    main: Main,
    argc: c_int,
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
) -> ! {
    let _ = alone;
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
const O_NONBLOCK: c_int = 0o4000;
/// # Safety
/// fd must be valid for exclusive writes of two c_int values.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn pipe2(fd: *mut c_int, flags: c_int) -> c_int {
    if flags == 0 {
        return unsafe { pipe(fd) };
    }
    // SAFETY: pipe2 writes two integers to the caller's exclusive array.
    let r = unsafe { syscall3(293, fd as usize, flags as usize, 0) };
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
                // SAFETY: F_SETFD takes only a descriptor and a flag word.
                let _ = unsafe { syscall3(72, d, 2, 1) };
            }
            if flags & O_NONBLOCK != 0 {
                // SAFETY: F_SETFL takes only a descriptor and a flag word.
                let _ = unsafe { syscall3(72, d, 4, O_NONBLOCK as usize) };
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
    ".hidden __lseek",
    ".weak lseek",
    ".set lseek, __lseek",
    ".weak __stack_chk_fail_local",
    ".hidden __stack_chk_fail_local",
    ".set __stack_chk_fail_local, __stack_chk_fail",
);

// Preserve the varargs register ABI using tiny assembly adapters. An absent
// optional mode is never read by Rust logic or passed to Linux.
#[cfg(all(not(test), target_arch = "x86_64"))]
core::arch::global_asm!(
    ".section .text.open,\"ax\",@progbits",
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
    ".section .text.openat,\"ax\",@progbits",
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
unsafe extern "C" fn __velc_open(path: *const c_char, flags: c_int, mode: u32) -> c_int {
    let call = checks::open_args(None, path as usize, flags, mode);
    // SAFETY: the open caller supplies a path readable through its terminating zero.
    opened(
        unsafe { point(call.nr, call.a, call.b, call.c, 0, 0, 0) },
        flags,
    )
}
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn __velc_openat(
    dir: c_int,
    path: *const c_char,
    flags: c_int,
    mode: u32,
) -> c_int {
    let call = checks::open_args(Some(dir), path as usize, flags, mode);
    // SAFETY: the openat caller supplies a path readable through its terminating zero.
    wrap(unsafe { point(call.nr, call.a, call.b, call.c, call.d, 0, 0) }) as c_int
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
// Keep the three pieces of the ordinary registry out of Arm's merged globals.
#[unsafe(link_section = ".bss.velc_exit_builtin")]
static mut EXIT_BUILTIN: ExitBlock = ExitBlock {
    prev: ptr::null_mut(),
    len: 0,
    entries: [ExitEntry::EMPTY; hooks::CAPACITY],
};
#[unsafe(link_section = ".bss.velc_exit_head")]
static mut EXIT_HEAD: *mut ExitBlock = ptr::null_mut();
#[unsafe(link_section = ".bss.velc_exit_phase")]
static mut EXIT_PHASE: Phase = Phase::Collecting;

// 0 unlocked, 1 privately owned, 2 owned with possible waiters. Park only
// after publishing contention, and wake on release of state 2. This gate
// protects all registry pointers, initialized slots, lengths and phase changes.
// No user callback runs under it. Linux futex ownership/liveness is trusted.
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
        // SAFETY: FUTEX_WAIT_PRIVATE reads the static atomic word, with no timeout.
        let _ = unsafe {
            syscall6(
                202,
                (&raw const EXIT_GATE).expose_provenance(),
                128,
                2,
                0,
                0,
                0,
            )
        };
    }
}
#[inline(always)]
fn exit_gate_leave() {
    if hooks::wake_exit_waiter(EXIT_GATE.swap(0, Access::Release)) {
        // SAFETY: FUTEX_WAKE_PRIVATE names the same live, aligned atomic word.
        let _ = unsafe {
            syscall6(
                202,
                (&raw const EXIT_GATE).expose_provenance(),
                129,
                1,
                0,
                0,
                0,
            )
        };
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
        let Some(slot) = hooks::quick_push(QUICK_COUNT) else {
            return -1;
        };
        (&raw mut QUICK_ENTRIES)
            .cast::<Option<Hook>>()
            .add(slot.index)
            .write(Some(callback));
        QUICK_COUNT = slot.new_len;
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

verus! {
// Matches musl's no-op entry point; callbacks drain in exit().
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __cxa_finalize(_dso: *mut u8)
    opens_invariants none
    no_unwind
{}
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
                // SAFETY: anonymous mmap allocates fresh pages without replacing existing ones.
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

core::arch::global_asm!(".hidden __velc_run_exit_hooks");
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_run_exit_hooks() {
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
                        // SAFETY: this empty, detached block owns its anonymous mapping.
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

// The static loader has one image.
static IMAGE_BASE: Settled<usize> = Settled::new(0);
static IMAGE_PHDR: Settled<Raw<Phdr>> = Settled::new(Raw(ptr::null_mut()));
static IMAGE_COUNT: Settled<usize> = Settled::new(0);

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
            IMAGE_PHDR.get().0,
            IMAGE_COUNT.get(),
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
        address: IMAGE_BASE.get(),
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
