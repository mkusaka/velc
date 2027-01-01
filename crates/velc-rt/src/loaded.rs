//! Runtime half of the dynamic program: thread records and TLS modules.
//!
//! Module ids are dense. Ids up to the number of startup modules live in the
//! static block of every thread, above the thread pointer or below it. For later ids the
//! loader reserves memory for every live thread before the load can succeed,
//! and a thread takes its part on first use; the creator of a later thread
//! gives it complete images. Definitions are append-only, and the loader
//! publishes them while it holds its own lock and keeps threads from starting.
//!
//! Trusted here: mapping contents, the loader's table, and the kernel.
use super::dynamic::{self, Definition};
use super::{
    __environ, __stack_chk_guard, _Exit, AUXV, Alone, IMAGE_BASE, Main, Raw, Settled, TLS_TEMPLATE,
    Template, checks, copy_template, current_tp, enter_secure, failed, populate, program_name,
    release_image, reset_image, reset_thread_after_fork_or_start, syscall3, syscall6, take_record,
};
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
use core::sync::atomic::{AtomicI32, AtomicPtr, AtomicUsize, Ordering::*};

core::arch::global_asm!(
    ".hidden __velc_ld_begin",
    ".hidden __velc_ld_static",
    ".hidden __velc_ld_module",
    ".hidden __velc_ld_publish",
    ".hidden __velc_ld_secure",
    ".hidden __velc_ld_main",
    ".hidden __velc_tls_address",
);

/// One startup module; `offset` is the distance of its image from TP. It wraps
/// around where images are below TP.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Module {
    source: usize,
    files: usize,
    memory: usize,
    offset: usize,
}
/// Where TP is in the record.
#[cfg(target_arch = "aarch64")]
const TP: usize = checks::TCB_BYTES;
#[cfg(target_arch = "x86_64")]
const TP: usize = 0;
static TABLE: Settled<Raw<Module>> = Settled::new(Raw(ptr::null_mut()));
static STARTUP: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static DYNAMIC: AtomicUsize = AtomicUsize::new(0);

/// Slots kept in the thread record itself; the rest are in mapped blocks.
const INLINE: usize = 32;
const DEFINITIONS: usize = 38;
const SLOTS: usize = 511;

/// Equal parts of one mapping, one for each thread alive when it was made.
#[repr(C)]
struct Reserve {
    base: usize,
    stride: usize,
    count: usize,
    taken: AtomicUsize,
}
impl Reserve {
    const fn none() -> Self {
        Self {
            base: 0,
            stride: 0,
            count: 0,
            taken: AtomicUsize::new(0),
        }
    }
    fn new(bytes: usize, count: usize) -> Option<Self> {
        let stride = crate::tls_above::stride(bytes, page_size())?;
        let base = anonymous(stride.checked_mul(count)?);
        (base != 0).then_some(Self {
            base,
            stride,
            count,
            taken: AtomicUsize::new(0),
        })
    }
    /// A part of zero-filled memory that nobody else has; zero without one.
    fn take(&self) -> usize {
        let i = self.taken.fetch_add(1, Relaxed);
        if i < self.count {
            self.base + i * self.stride
        } else {
            self.taken.store(self.count, Relaxed);
            0
        }
    }
    /// Return the whole mapping. No thread has seen the module yet.
    /// # Safety
    /// No thread may still use any part of the reserve.
    unsafe fn cancel(&mut self) {
        if self.base != 0 {
            // SAFETY: the caller has kept every slot private to this failed load.
            let _ = unsafe { syscall3(11, self.base, self.stride * self.count, 0) };
        }
        *self = Self::none();
    }
}

/// A dynamic module. The first module of each block of slots also holds the
/// memory in which the threads place that block.
#[repr(C)]
struct Entry {
    definition: Definition,
    images: Reserve,
    slots: Reserve,
}
fn opens_block(index: usize) -> bool {
    index >= INLINE && (index - INLINE).checked_rem(SLOTS) == Some(0)
}

fn page_size() -> usize {
    let auxv = AUXV.get().0;
    match unsafe { super::initial::lookup(auxv, 6, super::initial::pairs(auxv)) }.0 {
        0 => 4096,
        n => n,
    }
}

#[repr(C)]
struct Defined {
    next: AtomicPtr<Defined>,
    entries: [core::mem::MaybeUninit<Entry>; DEFINITIONS],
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
    // SAFETY: anonymous mmap requests new pages without replacing existing mappings.
    let map = unsafe { syscall6(9, 0, bytes, 3, 0x22, usize::MAX, 0) };
    if failed(map) { 0 } else { map }
}

/// Follow a chain of zero-filled blocks. `extend` gives the memory of the
/// block with a given position, or zero; nobody else extends the chain.
unsafe fn block<T>(
    head: *const AtomicPtr<T>,
    next: unsafe fn(*mut T) -> *const AtomicPtr<T>,
    steps: usize,
    extend: impl Fn(usize) -> usize,
) -> *mut T {
    let mut link = head;
    let mut position = 0;
    loop {
        let mut at = unsafe { (*link).load(Acquire) };
        if at.is_null() {
            let map = extend(position);
            if map == 0 {
                return ptr::null_mut();
            }
            at = ptr::with_exposed_provenance_mut::<T>(map);
            unsafe { (*link).store(at, Release) };
        }
        if steps == position {
            return at;
        }
        position += 1;
        link = unsafe { next(at) };
    }
}

unsafe fn entry(index: usize, extend: bool) -> *mut Entry {
    let at = unsafe {
        block(
            &raw const BLOCKS,
            Defined::next,
            index / DEFINITIONS,
            |_| if extend { anonymous(4096) } else { 0 },
        )
    };
    if at.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        (&raw mut (*at).entries)
            .cast::<Entry>()
            .add(index % DEFINITIONS)
    }
}

/// The slot of dynamic module `index` (from zero) in one thread.
unsafe fn slot(
    record: *mut u8,
    index: usize,
    extend: impl Fn(usize) -> usize,
) -> *const AtomicUsize {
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
    unsafe {
        (&raw const (*at).images)
            .cast::<AtomicUsize>()
            .add(rest % SLOTS)
    }
}

/// A TLS descriptor calls this, and its caller keeps the vector registers. The
/// resolver of AArch64 saves all of them; that of x86-64 only what SSE2 has, so
/// nothing outside of this file may be called there.
#[inline(always)]
unsafe fn copy_image(source: usize, to: *mut u8, bytes: usize) {
    // SAFETY: the caller has a template of this size and new memory for it.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        ptr::copy_nonoverlapping(ptr::with_exposed_provenance::<u8>(source), to, bytes);
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!("rep movsb", inout("rcx") bytes => _, inout("rsi") source => _,
            inout("rdi") to => _, options(nostack, preserves_flags));
    }
}

/// Fill zero-filled memory of the size that `d` asks for.
unsafe fn initialize(map: usize, d: Definition) -> usize {
    let image = dynamic::place(map, d);
    if image == 0 {
        _Exit(127);
    }
    let p = ptr::with_exposed_provenance_mut::<u8>(image);
    unsafe {
        p.sub(16).cast::<usize>().write_unaligned(map);
        p.sub(8).cast::<usize>().write_unaligned(d.mapping);
        copy_image(d.source, p, d.files);
    }
    image
}

/// The image of a published module in the calling thread.
#[inline(always)]
unsafe fn image(index: usize) -> usize {
    let slot = unsafe { slot(current_tp(), index, |_| 0) };
    if !slot.is_null() {
        let current = unsafe { (*slot).load(Acquire) };
        if current != 0 {
            return current;
        }
    }
    unsafe { first_use(index) }
}

/// Take this thread's part of the reserve. With signals blocked no handler
/// can take a second one, so there is one for every thread that needs it.
/// Only a thread that this library did not create can find it empty.
#[cold]
#[inline(never)]
unsafe fn first_use(index: usize) -> usize {
    let part = |r: &Reserve, bytes| match r.take() {
        0 => anonymous(bytes),
        map => map,
    };
    let all = u64::MAX;
    let mut old = 0u64;
    // SAFETY: rt_sigprocmask reads all and writes old, disjoint live eight-byte words.
    let _ = unsafe {
        syscall6(
            14,
            0,
            (&raw const all).expose_provenance(),
            (&raw mut old).expose_provenance(),
            8,
            0,
            0,
        )
    };
    let slot = unsafe {
        slot(current_tp(), index, |k| {
            part(&(*entry(INLINE + k * SLOTS, false)).slots, 4096)
        })
    };
    if slot.is_null() {
        _Exit(127);
    }
    let mut image = unsafe { (*slot).load(Acquire) };
    if image == 0 {
        let e = unsafe { &*entry(index, false) };
        let map = part(&e.images, e.definition.mapping);
        if map == 0 {
            _Exit(127);
        }
        image = unsafe { initialize(map, e.definition) };
        unsafe { (*slot).store(image, Release) };
    }
    // SAFETY: rt_sigprocmask reads only the saved eight-byte mask.
    let _ = unsafe { syscall6(14, 2, (&raw const old).expose_provenance(), 0, 8, 0, 0) };
    image
}

/// Give a thread that does not run yet every published image. The caller
/// keeps the loader out; after a failure it calls `drop_images`.
pub(super) unsafe fn dynamic_images(record: *mut u8) -> bool {
    for i in 0..DYNAMIC.load(Acquire) {
        let slot = unsafe { slot(record, i, |_| anonymous(4096)) };
        if slot.is_null() {
            return false;
        }
        let d = unsafe { (*entry(i, false)).definition };
        let map = anonymous(d.mapping);
        if map == 0 {
            return false;
        }
        unsafe { (*slot).store(initialize(map, d), Release) };
    }
    true
}

/// Threads being created, or -1 while the loader keeps them from starting.
static STARTING: AtomicI32 = AtomicI32::new(0);

fn enter_gate(next: impl Fn(i32) -> Option<i32>) {
    loop {
        let now = STARTING.load(Relaxed);
        match next(now) {
            Some(n) => {
                if STARTING
                    .compare_exchange_weak(now, n, Acquire, Relaxed)
                    .is_ok()
                {
                    return;
                }
            }
            None => {
                // SAFETY: FUTEX_WAIT_PRIVATE reads the static atomic word, with no timeout.
                let _ = unsafe {
                    syscall6(
                        202,
                        STARTING.as_ptr().expose_provenance(),
                        128,
                        now as usize,
                        0,
                        0,
                        0,
                    )
                };
            }
        }
    }
}
fn leave_gate(open: bool) {
    if open {
        // SAFETY: FUTEX_WAKE_PRIVATE names the same live, aligned atomic word.
        let _ = unsafe {
            syscall3(
                202,
                STARTING.as_ptr().expose_provenance(),
                129,
                i32::MAX as usize,
            )
        };
    }
}
#[unsafe(no_mangle)]
extern "C" fn __velc_threads_enter() {
    if ACTIVE.load(Relaxed) != 0 {
        enter_gate(|n| if n >= 0 { n.checked_add(1) } else { None });
    }
}
#[unsafe(no_mangle)]
extern "C" fn __velc_threads_leave() {
    if ACTIVE.load(Relaxed) != 0 {
        leave_gate(STARTING.fetch_sub(1, Release) == 1);
    }
}
/// The loader keeps threads from starting between these two calls.
#[unsafe(no_mangle)]
extern "C" fn __velc_ld_hold() {
    enter_gate(|n| if n == 0 { Some(-1) } else { None });
}
#[unsafe(no_mangle)]
extern "C" fn __velc_ld_resume() {
    STARTING.store(0, Release);
    leave_gate(true);
}
/// No other thread of the parent exists in a new process.
pub(super) fn after_fork() {
    STARTING.store(0, Relaxed);
}
core::arch::global_asm!(
    ".hidden __velc_threads_enter",
    ".hidden __velc_threads_leave",
    ".hidden __velc_ld_hold",
    ".hidden __velc_ld_resume",
    ".hidden __velc_ld_abandon",
);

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
        let tp = current_tp().addr() + TP;
        return unsafe { tp.wrapping_add((*TABLE.get().0.add(id - 1)).offset) }
            .wrapping_add(offset);
    }
    unsafe { image(id - startup - 1) }.wrapping_add(offset)
}

/// Copy the startup images into a new, zero-filled record. The result is the
/// image of the first, or zero without one.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_startup_images(record: usize) -> usize {
    let mut first = 0;
    for i in 0..STARTUP.load(Relaxed) {
        let m = unsafe { *TABLE.get().0.add(i) };
        let to = (record + TP).wrapping_add(m.offset);
        unsafe { copy_template(m.source, to, m.files) };
        if i == 0 {
            first = to;
        }
    }
    first
}

/// Give all images of the calling thread their first values again. False means that
/// this is no dynamic program.
pub(super) unsafe fn reset_images(record: *mut u8) -> bool {
    if ACTIVE.load(Relaxed) == 0 {
        return false;
    }
    for i in 0..STARTUP.load(Relaxed) {
        let m = unsafe { *TABLE.get().0.add(i) };
        let to = (record.addr() + TP).wrapping_add(m.offset);
        unsafe { reset_image(m.source, to, m.files, m.memory) };
    }
    for i in 0..DYNAMIC.load(Acquire) {
        let slot = unsafe { slot(record, i, |_| 0) };
        // The thread did not use what has no image yet.
        let image = if slot.is_null() {
            0
        } else {
            unsafe { (*slot).load(Acquire) }
        };
        if image != 0 {
            let d = unsafe { (*entry(i, false)).definition };
            unsafe { reset_image(d.source, image, d.files, d.memory) };
        }
    }
    true
}

/// Release the images of a thread that ends, with all signals blocked, or of
/// one that never ran.
pub(super) unsafe fn drop_images(record: *mut u8) {
    let count = DYNAMIC.load(Acquire);
    for i in 0..count {
        let slot = unsafe { slot(record, i, |_| 0) };
        if slot.is_null() {
            break;
        }
        let image = unsafe { (*slot).swap(0, AcqRel) };
        if image != 0 {
            unsafe { release_image(image, (*entry(i, false)).definition) };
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
        // SAFETY: this detached page of slots belongs only to the retiring record.
        let _ = unsafe { syscall3(11, at.expose_provenance(), 4096, 0) };
        at = next;
    }
}

/// Leaves everything as it was without the memory for the record.
unsafe fn enter(alone: &mut Alone, template: Template) -> bool {
    let record = unsafe { populate(&template, false) };
    if record == 0 {
        return false;
    }
    TLS_TEMPLATE.set(alone, Some(template));
    unsafe {
        take_record(record);
        reset_thread_after_fork_or_start(alone);
    }
    true
}

/// Give the interpreter a complete thread record before it loads anything.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_begin(
    argv: *mut *mut c_char,
    envp: *mut *mut c_char,
    auxv: *const usize,
) {
    // SAFETY: the interpreter calls this first, before it loads anything.
    let mut alone = unsafe { Alone::claim() };
    AUXV.set(&mut alone, Raw(auxv.cast_mut()));
    unsafe {
        __environ = envp;
        let (random, _) = super::initial::lookup(auxv, 25, super::initial::pairs(auxv));
        let entropy = if random == 0 {
            (&raw const __stack_chk_guard)
                .addr()
                .wrapping_mul(1_103_515_245)
        } else {
            ptr::with_exposed_provenance::<usize>(random).read_unaligned()
        };
        let canary = checks::guard_from_entropy(entropy as u64) as usize;
        __stack_chk_guard = canary;
        // Pull the strong gates when startup can activate them.
        #[cfg(target_arch = "x86_64")]
        core::hint::black_box((
            __velc_threads_enter as *const (),
            __velc_threads_leave as *const (),
        ));
        ACTIVE.store(1, Relaxed);
        #[cfg(target_arch = "aarch64")]
        let offset = crate::tls_above::GAP;
        #[cfg(target_arch = "x86_64")]
        let offset = 0;
        let Some(envelope) = checks::tcb_envelope(offset, checks::MIN_TP_ALIGN) else {
            _Exit(127)
        };
        let made = enter(
            &mut alone,
            Template {
                source: 0,
                initialized: 0,
                bytes: 0,
                offset,
                align: checks::MIN_TP_ALIGN,
                envelope,
                present: false,
                canary,
            },
        );
        if !made {
            _Exit(127);
        }
        program_name::initialize(argv.read(), auxv);
    }
}

/// Replace the early record by one with room for every startup module.
/// `span` counts bytes from TP; the table must stay valid for ever.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_static(
    table: *const Module,
    count: usize,
    span: usize,
    align: usize,
) -> bool {
    let Some(mut template) = TLS_TEMPLATE.get() else {
        return false;
    };
    if span < template.offset || align < checks::MIN_TP_ALIGN {
        return false;
    }
    let Some(envelope) = checks::tcb_envelope(span, align) else {
        return false;
    };
    template.bytes = span - template.offset;
    #[cfg(target_arch = "x86_64")]
    {
        template.offset = span;
    }
    template.align = align;
    template.envelope = envelope;
    // SAFETY: the interpreter calls this before any code of the program runs.
    let mut alone = unsafe { Alone::claim() };
    TABLE.set(&mut alone, Raw(table.cast_mut()));
    STARTUP.store(count, Relaxed);
    let old = current_tp();
    unsafe {
        let (map, len) = (
            old.add(216).cast::<usize>().read(),
            old.add(224).cast::<usize>().read(),
        );
        if !enter(&mut alone, template) {
            return false;
        }
        // SAFETY: enter installed the new record before this old mapping is released.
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
    let index = id - startup - 1;
    let entry = unsafe { entry(index, true) };
    if entry.is_null() {
        return false;
    }
    // Read without a lock, and enough parts all the same. The loader holds `STARTING`
    // until the module is visible, and the whole of `pthread_create`, its failures
    // too, is inside the same gate, so the number can only fall. A thread that
    // is not counted any more is ending with its signals blocked: it runs no
    // code of the program and asks for no part. A later one gets its image from its creator.
    let threads = velc_lock::threads::LIVE.number();
    let Some(mut images) = Reserve::new(d.mapping, threads) else {
        return false;
    };
    let slots = if opens_block(index) {
        let Some(slots) = Reserve::new(4096, threads) else {
            // SAFETY: the failed allocation left images unpublished.
            unsafe { images.cancel() };
            return false;
        };
        slots
    } else {
        Reserve::none()
    };
    unsafe {
        entry.write(Entry {
            definition: d,
            images,
            slots,
        });
    }
    true
}

/// Return the memory of recorded modules up to `last` that a failed load
/// leaves unpublished.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_abandon(last: usize) {
    for i in DYNAMIC.load(Relaxed)..last.saturating_sub(STARTUP.load(Relaxed)) {
        unsafe {
            let e = entry(i, false);
            // SAFETY: neither reserve of this abandoned module was published.
            (*e).images.cancel();
            (*e).slots.cancel();
        }
    }
}

/// Make every recorded module up to `last` visible to all threads.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_publish(last: usize) {
    DYNAMIC.store(last.saturating_sub(STARTUP.load(Relaxed)), Release);
}

/// The loader found that the program is privileged. No program code has run.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_secure() {
    unsafe { enter_secure(&mut Alone::claim()) };
}

/// Run the program after the interpreter has prepared it.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_main(
    main: Main,
    argc: c_int,
    argv: *mut *mut c_char,
    base: usize,
) -> ! {
    // SAFETY: the interpreter calls this last, before any code of the program runs.
    let mut alone = unsafe { Alone::claim() };
    IMAGE_BASE.set(&mut alone, base);
    unsafe {
        let envp = argv.add(argc as usize + 1);
        __environ = envp;
        program_name::initialize(argv.read(), AUXV.get().0);
        super::invoke_main(alone, main, argc, argv, envp)
    }
}

/// Resolver of dynamic TLS descriptors whose image does not exist yet.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tlsdesc_create(argument: *const [usize; 3]) -> *mut c_void {
    let [_, id, offset] = unsafe { argument.read() };
    ptr::with_exposed_provenance_mut(unsafe { __velc_tls_address(id, offset) })
}
core::arch::global_asm!(".hidden __velc_tlsdesc_create");
