#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
use core::{
    cell::UnsafeCell,
    ffi::c_void,
    mem, ptr,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};
use vstd::prelude::*;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

type Key = u32;
type Dtor = Option<unsafe extern "C" fn(*mut c_void)>;
const KEYS: usize = 128;
const ROUNDS: usize = 4;
const EINVAL: i32 = 22;
const EAGAIN: i32 = 11;

verus! {
fn find_free(live: &[bool; 128], generations: &[usize; 128], first: usize) -> (r: Option<usize>)
    requires first < 128
    ensures
        r.is_some() ==> r.unwrap() < 128 && !live[r.unwrap() as int] && generations[r.unwrap() as int] < usize::MAX,
        r.is_none() ==> forall |j: int| 0 <= j < 128 ==> #[trigger] live[j] || generations[j] == usize::MAX,
        r.is_some() && r.unwrap() >= first ==> forall |j: int| first <= j < r.unwrap() ==> #[trigger] live[j] || generations[j] == usize::MAX,
        r.is_some() && r.unwrap() < first ==> forall |j: int| (0 <= j < r.unwrap() || first <= j < 128) ==> #[trigger] live[j] || generations[j] == usize::MAX,
{
    let mut i = first;
    while i < 128
        invariant first <= i <= 128, first < 128,
            forall |j: int| first <= j < i ==> #[trigger] live[j] || generations[j] == usize::MAX,
        decreases 128 - i
    {
        if usable(live[i], generations[i]) { return Some(i); }
        i += 1;
    }
    i = 0;
    while i < first && i < 128
        invariant i <= first < 128,
            forall |j: int| 0 <= j < i ==> #[trigger] live[j] || generations[j] == usize::MAX,
            forall |j: int| first <= j < 128 ==> #[trigger] live[j] || generations[j] == usize::MAX,
        decreases first - i
    {
        if usable(live[i], generations[i]) { return Some(i); }
        i += 1;
    }
    assert forall |j:int| 0 <= j < 128 implies #[trigger] live[j] || generations[j] == usize::MAX by {
        if j < first { assert(live[j] || generations[j] == usize::MAX); }
        else { assert(live[j] || generations[j] == usize::MAX); }
    }
    None
}

fn bump(g: usize) -> (r: Option<usize>)
    ensures r.is_some() <==> g < usize::MAX,
            r.is_some() ==> r.unwrap() > g && r.unwrap() == g + 1,
{ g.checked_add(1) }

fn usable(live: bool, g: usize) -> (r: bool)
    ensures r <==> !live && g < usize::MAX
{ !live && g != usize::MAX }

/// An owner is the generation of a live key, or zero.
fn current(local: usize, owner: usize) -> (r: bool)
    ensures r <==> local == owner && owner != 0
{ owner != 0 && local == owner }

fn key_index(k: u32) -> (r: Option<usize>)
    ensures r.is_some() <==> k < 128, r.is_some() ==> r.unwrap() == k && r.unwrap() < 128
{ if k < 128 { Some(k as usize) } else { None } }

fn slot_offset(index: usize) -> (r: usize)
    requires index < 128
    ensures r == index * 16, r + 16 <= 2048, r % 8 == 0
{ assert((index * 16) % 8 == 0) by (nonlinear_arith);
  index * 16 }

fn keep_round(round: usize, made_call: bool) -> (r: bool)
    ensures r <==> round < 4 && made_call
{ round < 4 && made_call }
}

struct Table {
    next: usize,
    generations: [usize; KEYS],
    live: [bool; KEYS],
    dtors: [Dtor; KEYS],
}
struct State {
    lock: AtomicBool,
    table: UnsafeCell<Table>,
}
// Every runtime reference to the table is scoped by with_table and the single atomic lock.
unsafe impl Sync for State {}
static STATE: State = State {
    lock: AtomicBool::new(false),
    table: UnsafeCell::new(Table {
        next: 0,
        generations: [0; KEYS],
        live: [false; KEYS],
        dtors: [None; KEYS],
    }),
};
/// The generation of each live key, else zero. Written under the lock and read
/// without it, so that a signal handler can use a key at any time. Whatever hands
/// a key to another thread also orders these relaxed accesses.
static OWNERS: [AtomicUsize; KEYS] = [const { AtomicUsize::new(0) }; KEYS];

fn lock() {
    loop {
        if STATE
            .lock
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            break;
        }
        while STATE.lock.load(Ordering::Relaxed) {
            core::hint::spin_loop();
        }
    }
}
fn unlock() {
    STATE.lock.store(false, Ordering::Release);
}

fn with_table<T>(f: impl FnOnce(&mut Table) -> T) -> T {
    lock();
    let result = f(unsafe { &mut *STATE.table.get() });
    unlock();
    result
}

#[derive(Clone, Copy)]
#[repr(C)]
struct Slot {
    generation: usize,
    value: *mut c_void,
}
const EMPTY: Slot = Slot {
    generation: 0,
    value: ptr::null_mut(),
};
const _: () = assert!(mem::size_of::<Slot>() == 16 && mem::align_of::<Slot>() == 8);

unsafe extern "C" {
    fn __velc_tsd_slots() -> *mut c_void;
}

/// The value of `key_table` in velc-rt, which `__velc_tsd_slots` returns.
const SLOTS_OFFSET: usize = 320;

/// The slots of this thread, without a call.
#[inline(always)]
unsafe fn slots() -> *mut c_void {
    let record: *mut u8;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!("mov {}, fs:[0]", out(reg) record, options(nostack, readonly, preserves_flags));
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        record = arch::thread_record();
    }
    unsafe { record.add(SLOTS_OFFSET).cast() }
}

unsafe fn slot(base: *mut c_void, idx: usize) -> *mut Slot {
    unsafe { base.cast::<u8>().add(slot_offset(idx)).cast::<Slot>() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_key_create(out: *mut Key, dtor: Dtor) -> i32 {
    let key = with_table(|table| {
        let i = find_free(&table.live, &table.generations, table.next)?;
        let generation = bump(*table.generations.get(i)?)?;
        *table.generations.get_mut(i)? = generation;
        *table.live.get_mut(i)? = true;
        *table.dtors.get_mut(i)? = dtor;
        table.next = i;
        OWNERS.get(i)?.store(generation, Ordering::Relaxed);
        Some(i as Key)
    });
    match key {
        Some(key) => {
            unsafe { out.write(key) };
            0
        }
        None => EAGAIN,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_delete(key: Key) -> i32 {
    let Some(i) = key_index(key) else {
        return EINVAL;
    };
    with_table(|table| {
        if !table.live[i] {
            return EINVAL;
        }
        OWNERS[i].store(0, Ordering::Relaxed);
        table.live[i] = false;
        table.dtors[i] = None;
        0
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_tsd_get(key: Key) -> *mut c_void {
    let Some(i) = key_index(key) else {
        return ptr::null_mut();
    };
    let s = unsafe { slot(slots(), i) };
    let owner = OWNERS[i].load(Ordering::Relaxed);
    if current(
        unsafe { (&raw const (*s).generation).read_volatile() },
        owner,
    ) {
        unsafe { (&raw const (*s).value).read_volatile() }
    } else {
        ptr::null_mut()
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setspecific(key: Key, value: *const c_void) -> i32 {
    let Some(i) = key_index(key) else {
        return EINVAL;
    };
    let owner = OWNERS[i].load(Ordering::Relaxed);
    if owner == 0 {
        return EINVAL;
    }
    // Only this thread and its signal handlers use the slot. A handler that
    // runs between the writes sees no value instead of one of an older key.
    unsafe {
        let s = slot(slots(), i);
        let generation = &raw mut (*s).generation;
        let place = &raw mut (*s).value;
        if generation.read_volatile() == owner {
            place.write_volatile(value.cast_mut());
        } else {
            generation.write_volatile(0);
            place.write_volatile(value.cast_mut());
            generation.write_volatile(owner);
        }
    }
    0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_tsd_destructors() {
    let base = unsafe { __velc_tsd_slots() };
    for round in 1..=ROUNDS {
        let mut called = false;
        for i in 0..KEYS {
            let job = with_table(|table| {
                let p = unsafe { slot(base, i) };
                let s = unsafe { p.replace(EMPTY) };
                if current(s.generation, OWNERS[i].load(Ordering::Relaxed)) && !s.value.is_null() {
                    table.dtors[i].map(|d| (d, s.value))
                } else {
                    None
                }
            });
            if let Some((dtor, value)) = job {
                called = true;
                // Callback may reenter TSD; no table reference or lock escapes.
                unsafe { dtor(value) };
            }
        }
        if !keep_round(round, called) {
            break;
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_atfork(who: i32) {
    if who < 0 {
        lock();
    } else {
        unlock();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tss_create(out: *mut Key, dtor: Dtor) -> i32 {
    if unsafe { __pthread_key_create(out, dtor) } == 0 {
        0
    } else {
        2
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tss_delete(key: Key) {
    __pthread_key_delete(key);
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tss_set(key: Key, value: *mut c_void) -> i32 {
    if unsafe { pthread_setspecific(key, value) } == 0 {
        0
    } else {
        2
    }
}

core::arch::global_asm!(
    r#"
    .hidden __pthread_key_create
    .hidden __pthread_key_delete
    .hidden __pthread_key_atfork
    .hidden __velc_tsd_get
    .hidden __velc_tsd_destructors
    .weak pthread_key_create
    .set pthread_key_create, __pthread_key_create
    .weak pthread_key_delete
    .set pthread_key_delete, __pthread_key_delete
    .weak pthread_getspecific
    .set pthread_getspecific, __velc_tsd_get
    .weak tss_get
    .set tss_get, __velc_tsd_get
"#
);
