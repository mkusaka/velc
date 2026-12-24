//! Bounded, lazily mapped pools for the most common small allocations.
use core::cell::UnsafeCell;
use core::hint::spin_loop;
use core::ptr;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};

use super::allocator::{Header, map, unmap};
use super::pool_logic::{self, SlotStack};

const SLOT_OFFSET: usize = 32;
const SMALL_SLAB: usize = 128 * 1024;
const BURST_SLAB: usize = 512 * 1024;
const _: () = assert!(super::allocator::HEADER <= SLOT_OFFSET);

struct State {
    base: *mut u8,
    ids: SlotStack,
}

pub(super) struct Class {
    locked: AtomicBool,
    state: UnsafeCell<State>,
    pub(super) capacity: usize,
    slots: usize,
    slab: usize,
    trim: bool,
}

// SAFETY: the atomic lock is the only entrance to &mut State.
unsafe impl Sync for Class {}

static PUBLISH: AtomicBool = AtomicBool::new(false);

#[inline(always)]
fn lock(word: &AtomicBool) {
    while word.swap(true, Ordering::Acquire) {
        while word.load(Ordering::Relaxed) {
            spin_loop();
        }
    }
}

#[cold]
#[inline(never)]
fn contended(word: &AtomicBool, spread: Option<&AtomicUsize>) {
    if let Some(s) = spread
        && s.load(Ordering::Relaxed) < BANKS
    {
        s.fetch_or(BANKS, Ordering::Relaxed);
    }
    while word.load(Ordering::Relaxed) {
        spin_loop();
    }
    lock(word);
}
#[cfg(velc_allocator_fork_probe)]
unsafe extern "C" {
    fn __test_alloc_class_acquired();
    fn __test_fork_class_blocked();
}

impl Class {
    const fn new(capacity: usize, slab: usize) -> Self {
        Self::configured(capacity, slab, false)
    }
    const fn configured(capacity: usize, slab: usize, trim: bool) -> Self {
        assert!(slab / (capacity + SLOT_OFFSET) <= 2730);
        assert!(capacity.is_multiple_of(16) && slab.is_multiple_of(4096));
        Self {
            locked: AtomicBool::new(false),
            state: UnsafeCell::new(State {
                base: ptr::null_mut(),
                ids: SlotStack::empty(),
            }),
            capacity,
            trim,
            slots: slab / (capacity + SLOT_OFFSET),
            slab,
        }
    }

    #[inline(always)]
    fn with_state<R>(&self, spread: Option<&AtomicUsize>, f: impl FnOnce(&mut State) -> R) -> R {
        if self.locked.swap(true, Ordering::Acquire) {
            contended(&self.locked, spread);
        }
        #[cfg(velc_allocator_fork_probe)]
        unsafe {
            __test_alloc_class_acquired();
        }
        let res = f(unsafe { &mut *self.state.get() });
        self.locked.store(false, Ordering::Release);
        res
    }

    fn acquire(&'static self, size: usize, spread: &AtomicUsize) -> Option<*mut u8> {
        self.with_state(Some(spread), |state| {
            if state.base.is_null() {
                state.base = unsafe { map(self.slab) }.ok()?;
            }
            let placement =
                state
                    .ids
                    .take_offset(self.slots, self.capacity + SLOT_OFFSET, self.slab)?;
            let data = unsafe { state.base.add(placement.data) };
            let meta = unsafe { state.base.add(placement.head).cast::<Header>() };
            unsafe {
                meta.write(Header {
                    base: ptr::from_ref(self).cast_mut().cast(),
                    mapped_len: 0,
                    requested: size,
                });
            }
            Some(data)
        })
    }

    pub(super) unsafe fn release(&self, data: *mut u8) {
        self.with_state(None, |state| {
            state.ids.put_address(
                state.base.addr(),
                data.addr(),
                self.capacity + SLOT_OFFSET,
                self.slots,
            );
            if self.trim && state.ids.reset_idle(self.slots) {
                unsafe { unmap(state.base, self.slab) };
                state.base = ptr::null_mut();
            }
        });
    }
}

static CLASSES: [Class; 9] = [
    Class::new(16, SMALL_SLAB),
    Class::new(32, SMALL_SLAB),
    Class::new(64, SMALL_SLAB),
    Class::new(128, SMALL_SLAB),
    Class::new(256, SMALL_SLAB),
    Class::new(512, BURST_SLAB),
    Class::new(1024, SMALL_SLAB),
    Class::new(2048, SMALL_SLAB),
    Class::new(4096, SMALL_SLAB),
];

// The primary class remains the same fast path and unchanging owner address.
// Extra descriptors have process lifetime. A descriptor's anonymous payload can
// be released under the individual class lock once the proved slot set is empty.
const BANKS: usize = 128;
struct Tier {
    hot: [AtomicUsize; 4],
    extra: [AtomicPtr<Class>; BANKS - 1],
}
static TIERS: [Tier; 9] = [const {
    Tier {
        hot: [
            AtomicUsize::new(0),
            AtomicUsize::new(1),
            AtomicUsize::new(2),
            AtomicUsize::new(3),
        ],
        extra: [const { AtomicPtr::new(ptr::null_mut()) }; BANKS - 1],
    }
}; 9];
#[inline(never)]
fn fresh(t: &Tier, bank: usize, primary: &Class) -> Option<&'static Class> {
    let cell = t.extra.get(bank.checked_sub(1)?)?;
    let prev = cell.load(Ordering::Acquire);
    if !prev.is_null() {
        return Some(unsafe { &*prev });
    }
    // Only publication of a previously absent descriptor uses this gate. A fork
    // cannot see an in-progress descriptor mapping or a newly published owner
    // omitted from its lock inventory. Existing allocation/free never takes it.
    lock(&PUBLISH);
    let result = publish(
        cell,
        primary,
        bank,
        t.hot[0].load(Ordering::Relaxed) >= BANKS,
    );
    PUBLISH.store(false, Ordering::Release);
    result
}
fn publish(
    cell: &AtomicPtr<Class>,
    primary: &Class,
    bank: usize,
    spread: bool,
) -> Option<&'static Class> {
    let found = cell.load(Ordering::Acquire);
    if !found.is_null() {
        return Some(unsafe { &*found });
    }
    // The Linux allocator rounds arbitrary lengths to native pages. Metadata is
    // in a separate mapping from payloads, never indexed by a caller-provided ID.
    let len = core::mem::size_of::<Class>();
    let p = unsafe { map(len) }.ok()?.cast::<Class>();
    unsafe {
        p.write(Class {
            locked: AtomicBool::new(false),
            state: UnsafeCell::new(State {
                base: ptr::null_mut(),
                ids: SlotStack::empty(),
            }),
            capacity: primary.capacity,
            slots: primary.slots,
            slab: primary.slab,
            trim: pool_logic::stripe_trim(bank, spread),
        });
    }
    cell.store(p, Ordering::Release);
    Some(unsafe { &*p })
}
#[inline(always)]
fn save_hint(cell: &AtomicUsize, lane: usize, tagged: usize, b: usize) {
    if lane == 0 {
        let _ = cell.compare_exchange(
            tagged,
            pool_logic::hint_word(tagged, b),
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    } else {
        cell.store(b, Ordering::Relaxed);
    }
}
pub(super) fn acquire(size: usize) -> Option<*mut u8> {
    let index = pool_logic::route(size)?;
    let class = CLASSES.get(index)?;
    let tier = TIERS.get(index)?;
    let tagged = tier.hot[0].load(Ordering::Relaxed);
    if tagged == 0
        && let Some(p) = class.acquire(size, &tier.hot[0])
    {
        return Some(p);
    }
    search(size, class, tier, tagged)
}
#[inline(never)]
fn search(size: usize, class: &'static Class, tier: &Tier, tagged: usize) -> Option<*mut u8> {
    // FS:48 is the native TCB's kernel task id (refreshed by ordinary fork).
    // The zero value is valid as a hint as well. Different live tasks may
    // collide, and no caller-visible state or free route depends on this hint.
    let lane = if tagged >= BANKS {
        let tid: u32;
        unsafe {
            #[cfg(target_arch = "x86_64")]
            core::arch::asm!("mov {0:e}, fs:[48]",out(reg)tid,options(nostack,readonly,preserves_flags));
            #[cfg(target_arch = "aarch64")]
            {
                tid = crate::arch::thread_record()
                    .add(48)
                    .cast::<u32>()
                    .read_volatile() as _;
            }
        }
        pool_logic::stripe_lane(tid)
    } else {
        0
    };
    let hint = tier.hot.get(lane)?;
    let hot = if lane == 0 {
        pool_logic::hint_bank(tagged)
    } else {
        hint.load(Ordering::Relaxed)
    };
    let count = pool_logic::bank_count(class.capacity);
    if hot >= count {
        return None;
    }
    let mut vacant = None;
    for step in usize::from(tagged == 0)..count {
        let b = pool_logic::bank_index(hot, step, count);
        let c = if b == 0 {
            class
        } else {
            let p = tier.extra.get(b - 1)?.load(Ordering::Acquire);
            if p.is_null() {
                if b == lane
                    && step == 0
                    && let Some(c) = fresh(tier, b, class)
                    && let Some(p) = c.acquire(size, &tier.hot[0])
                {
                    return Some(p);
                }
                if vacant.is_none() {
                    vacant = Some(b);
                }
                continue;
            }
            unsafe { &*p }
        };
        if let Some(p) = c.acquire(size, &tier.hot[0]) {
            if b != hot {
                save_hint(hint, lane, tagged, b);
            }
            return Some(p);
        }
    }
    let b = vacant?;
    let p = fresh(tier, b, class)?.acquire(size, &tier.hot[0])?;
    save_hint(hint, lane, tagged, b);
    Some(p)
}

// No normal operation nests a Class lock inside another. Only fork holds the
// publication lock and arbitrarily many classes. The child inherits those
// locks owned by its sole surviving thread, with a complete stable inventory.
#[inline(never)]
fn visit(class: usize, bank: usize, acquire: bool) {
    let c = if bank == 0 {
        CLASSES.get(class)
    } else {
        TIERS
            .get(class)
            .and_then(|t| t.extra.get(bank - 1))
            .and_then(|c| {
                let p = c.load(Ordering::Acquire);
                if p.is_null() {
                    None
                } else {
                    Some(unsafe { &*p })
                }
            })
    };
    if let Some(c) = c {
        if acquire {
            #[cfg(velc_allocator_fork_probe)]
            if c.locked.load(Ordering::Acquire) {
                unsafe {
                    __test_fork_class_blocked();
                }
            }
            lock(&c.locked);
        } else {
            c.locked.store(false, Ordering::Release);
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn __velc_alloc_fork_gate(acquire: bool) {
    if cfg!(velc_mmap_only) {
        return;
    }
    if acquire {
        lock(&PUBLISH);
    }
    let mut step = 0;
    while let Some((class, bank)) = pool_logic::fork_coordinate(step, acquire) {
        visit(class, bank, acquire);
        step += 1;
    }
    if !acquire {
        PUBLISH.store(false, Ordering::Release);
    }
}
core::arch::global_asm!(".hidden __velc_alloc_fork_gate");
