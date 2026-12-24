//! Runtime half of the dynamic program: thread records and TLS modules.
//!
//! Module ids are dense. Ids up to the number of startup modules live in the
//! static block above the thread pointer of every thread; later ids are
//! created for each thread on first use. Definitions are append-only, and the
//! loader publishes them while it holds its own lock.
//!
//! Trusted here: mapping contents, the loader's table, and the kernel.
use super::dynamic::{self, Definition};
use super::{
    AUXV, IMAGE_BASE, Main, TLS_TEMPLATE, Template, _Exit, __environ, __stack_chk_guard, checks,
    copy_template, current_tp, enter_secure, failed, populate, program_name, release_image,
    reset_thread_after_fork_or_start, syscall3, syscall6,
};
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::*};
use vstd::prelude::Ghost;

core::arch::global_asm!(
    ".hidden __velc_ld_begin",
    ".hidden __velc_ld_static",
    ".hidden __velc_ld_module",
    ".hidden __velc_ld_publish",
    ".hidden __velc_ld_secure",
    ".hidden __velc_ld_main",
    ".hidden __velc_tls_address",
);

/// One startup module; `offset` is the distance of its image above TP.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Module {
    source: usize,
    files: usize,
    memory: usize,
    offset: usize,
}
static mut TABLE: *const Module = ptr::null();
static STARTUP: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static DYNAMIC: AtomicUsize = AtomicUsize::new(0);

/// Slots kept in the thread record itself; the rest are in mapped blocks.
const INLINE: usize = 32;
const DEFINITIONS: usize = 102;
const SLOTS: usize = 511;

#[repr(C)]
struct Defined {
    next: AtomicPtr<Defined>,
    entries: [core::mem::MaybeUninit<Definition>; DEFINITIONS],
}
#[repr(C)]
struct Slots {
    next: AtomicPtr<Slots>,
    images: [AtomicUsize; SLOTS],
}
const _: () = {
    assert!(size_of::<Defined>() <= 4096);
    assert!(size_of::<Slots>() == 4096);
    assert!(size_of::<Module>() == 32);
};
impl Defined {
    unsafe fn next(p: *mut Self) -> *const AtomicPtr<Self> {
        unsafe { &raw const (*p).next }
    }
}
impl Slots {
    unsafe fn next(p: *mut Self) -> *const AtomicPtr<Self> {
        unsafe { &raw const (*p).next }
    }
}
static BLOCKS: AtomicPtr<Defined> = AtomicPtr::new(ptr::null_mut());

fn anonymous(bytes: usize) -> usize {
    let map = syscall6(9, 0, bytes, 3, 0x22, usize::MAX, 0);
    if failed(map) { 0 } else { map }
}

/// Follow a chain of zero-filled blocks, extending it when asked to. The
/// loser of a race, possible only against a signal handler, unmaps its block.
unsafe fn block<T>(
    head: *const AtomicPtr<T>,
    next: unsafe fn(*mut T) -> *const AtomicPtr<T>,
    mut steps: usize,
    extend: bool,
) -> *mut T {
    let mut link = head;
    loop {
        let mut at = unsafe { (*link).load(Acquire) };
        if at.is_null() {
            if !extend {
                return at;
            }
            let map = anonymous(4096);
            if map == 0 {
                return ptr::null_mut();
            }
            let fresh = ptr::with_exposed_provenance_mut::<T>(map);
            match unsafe { (*link).compare_exchange(ptr::null_mut(), fresh, AcqRel, Acquire) } {
                Ok(_) => at = fresh,
                Err(previous) => {
                    let _ = syscall3(11, map, 4096, 0);
                    at = previous;
                }
            }
        }
        if steps == 0 {
            return at;
        }
        steps -= 1;
        link = unsafe { next(at) };
    }
}

unsafe fn definition(index: usize, extend: bool) -> *mut Definition {
    let at = unsafe {
        block(
            &raw const BLOCKS,
            Defined::next,
            index / DEFINITIONS,
            extend,
        )
    };
    if at.is_null() {
        return ptr::null_mut();
    }
    unsafe { (&raw mut (*at).entries).cast::<Definition>().add(index % DEFINITIONS) }
}

/// The slot of dynamic module `index` (from zero) in the calling thread.
unsafe fn slot(record: *mut u8, index: usize, extend: bool) -> *const AtomicUsize {
    let inline = unsafe { record.add(checks::DTV_OFFSET).cast::<AtomicUsize>() };
    if index < INLINE {
        return unsafe { inline.add(index + 1) };
    }
    let rest = index - INLINE;
    let at = unsafe {
        block(
            inline.cast::<AtomicPtr<Slots>>(),
            Slots::next,
            rest / SLOTS,
            extend,
        )
    };
    if at.is_null() {
        return ptr::null();
    }
    unsafe { (&raw const (*at).images).cast::<AtomicUsize>().add(rest % SLOTS) }
}

unsafe fn image(index: usize) -> usize {
    let slot = unsafe { slot(current_tp(), index, true) };
    if slot.is_null() {
        _Exit(127);
    }
    let current = unsafe { (*slot).load(Acquire) };
    if current != 0 {
        return current;
    }
    let d = unsafe { definition(index, false).read() };
    let map = anonymous(d.mapping);
    let image = if map == 0 { 0 } else { dynamic::place(map, d) };
    if image == 0 {
        _Exit(127);
    }
    let p = ptr::with_exposed_provenance_mut::<u8>(image);
    unsafe {
        p.sub(16).cast::<usize>().write_unaligned(map);
        p.sub(8).cast::<usize>().write_unaligned(d.mapping);
        ptr::copy_nonoverlapping(ptr::with_exposed_provenance::<u8>(d.source), p, d.files);
    }
    match unsafe { (*slot).compare_exchange(0, image, AcqRel, Acquire) } {
        Ok(_) => image,
        Err(previous) => {
            unsafe { release_image(image, d) };
            previous
        }
    }
}

/// The address of `offset` in module `id`, if this is a dynamic program.
#[inline(always)]
pub(super) unsafe fn address(id: usize, offset: usize) -> Option<usize> {
    if ACTIVE.load(Relaxed) == 0 {
        return None;
    }
    Some(unsafe { __velc_tls_address(id, offset) })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tls_address(id: usize, offset: usize) -> usize {
    let startup = STARTUP.load(Relaxed);
    if id == 0 || id > startup + DYNAMIC.load(Acquire) {
        return 0;
    }
    if id <= startup {
        let tp = current_tp().addr() + checks::TCB_BYTES;
        return unsafe { tp + (*TABLE.add(id - 1)).offset }.wrapping_add(offset);
    }
    unsafe { image(id - startup - 1) }.wrapping_add(offset)
}

/// Copy the startup images into a new, zero-filled record.
pub(super) unsafe fn startup_images(record: usize) {
    for i in 0..STARTUP.load(Relaxed) {
        let m = unsafe { *TABLE.add(i) };
        let to = record + checks::TCB_BYTES + m.offset;
        unsafe { copy_template(m.source, to, m.files) };
    }
}

/// Release the images a thread created. The caller blocks all signals.
pub(super) unsafe fn drop_images() {
    let record = current_tp();
    let count = DYNAMIC.load(Acquire);
    for i in 0..count {
        let slot = unsafe { slot(record, i, false) };
        if slot.is_null() {
            break;
        }
        let image = unsafe { (*slot).swap(0, AcqRel) };
        if image != 0 {
            unsafe { release_image(image, definition(i, false).read()) };
        }
    }
    let first = unsafe { record.add(checks::DTV_OFFSET).cast::<AtomicPtr<Slots>>() };
    let mut at = if ACTIVE.load(Relaxed) == 0 {
        ptr::null_mut()
    } else {
        unsafe { (*first).swap(ptr::null_mut(), AcqRel) }
    };
    while !at.is_null() {
        let next = unsafe { (*at).next.load(Acquire) };
        let _ = syscall3(11, at.addr(), 4096, 0);
        at = next;
    }
}

unsafe fn enter(template: Template) {
    let record = unsafe { populate(&template, true) };
    if record == 0 {
        _Exit(127);
    }
    unsafe {
        TLS_TEMPLATE = Some(template);
        core::arch::asm!("msr tpidr_el0, {}", in(reg) record + crate::arch::RECORD_BYTES,
            options(nostack, preserves_flags));
        reset_thread_after_fork_or_start();
    }
}

/// Give the interpreter a complete thread record before it loads anything.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_begin(
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
    auxv: *const usize,
) {
    unsafe {
        AUXV = auxv;
        __environ = envp;
        let (random, _) = super::initial::lookup(auxv, 25, Ghost::assume_new());
        let entropy = if random == 0 {
            (&raw const __stack_chk_guard).addr().wrapping_mul(1_103_515_245)
        } else {
            ptr::with_exposed_provenance::<usize>(random).read_unaligned()
        };
        let canary = checks::guard_from_entropy(entropy as u64) as usize;
        __stack_chk_guard = canary;
        ACTIVE.store(1, Relaxed);
        let offset = crate::tls_above::GAP;
        let Some(envelope) = checks::tcb_envelope(offset, checks::MIN_TP_ALIGN) else {
            _Exit(127)
        };
        enter(Template {
            source: 0,
            initialized: 0,
            bytes: 0,
            offset,
            align: checks::MIN_TP_ALIGN,
            envelope,
            present: false,
            canary,
        });
        program_name::initialize(argv.read(), auxv);
    }
}

/// Replace the early record by one with room for every startup module.
/// `span` counts bytes above TP; the table must stay valid for ever.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_static(
    table: *const Module,
    count: usize,
    span: usize,
    align: usize,
) -> bool {
    let Some(mut template) = (unsafe { TLS_TEMPLATE }) else {
        return false;
    };
    if span < template.offset || align < checks::MIN_TP_ALIGN {
        return false;
    }
    let Some(envelope) = checks::tcb_envelope(span, align) else {
        return false;
    };
    template.bytes = span - template.offset;
    template.align = align;
    template.envelope = envelope;
    unsafe { TABLE = table };
    STARTUP.store(count, Relaxed);
    let old = current_tp();
    unsafe {
        let (map, len) = (
            old.add(216).cast::<usize>().read(),
            old.add(224).cast::<usize>().read(),
        );
        enter(template);
        let _ = syscall3(11, map, len, 0);
    }
    true
}

/// Record dynamic module `id` without making it visible. A failed load may
/// record the same id again with other contents.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_module(
    id: usize,
    source: usize,
    files: usize,
    memory: usize,
    align: usize,
) -> bool {
    let startup = STARTUP.load(Relaxed);
    if id <= startup + DYNAMIC.load(Relaxed) {
        return false;
    }
    let Some(d) = dynamic::define(source, files, memory, align) else {
        return false;
    };
    let entry = unsafe { definition(id - startup - 1, true) };
    if entry.is_null() {
        return false;
    }
    unsafe { entry.write(d) };
    true
}

/// Make every recorded module up to `last` visible to all threads.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_publish(last: usize) {
    DYNAMIC.store(last.saturating_sub(STARTUP.load(Relaxed)), Release);
}

/// The loader found that the program is privileged. No program code has run.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_secure() {
    unsafe { enter_secure() };
}

/// Run the program after the interpreter has prepared it.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_main(
    main: Main,
    argc: c_int,
    argv: *mut *mut c_char,
    base: usize,
) -> ! {
    unsafe {
        let envp = argv.add(argc as usize + 1);
        __environ = envp;
        IMAGE_BASE = base;
        program_name::initialize(argv.read(), AUXV);
        super::invoke_main(main, argc, argv, envp)
    }
}

/// Resolver of dynamic TLS descriptors whose image does not exist yet.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tlsdesc_create(argument: *const [usize; 3]) -> *mut c_void {
    let [_, id, offset] = unsafe { argument.read() };
    ptr::with_exposed_provenance_mut(unsafe { __velc_tls_address(id, offset) })
}
core::arch::global_asm!(".hidden __velc_tlsdesc_create");
