//! `lio_listio`: submit a list, then wait here or in a helper thread. The ghost state has
//! the right to the block that keeps a copy of the list meanwhile, one right for each
//! operation, and one to tell the program once that all of them are over.
#[cfg(verus_keep_ghost)]
use super::caller::{holds, valued};
use super::{
    Aiocb, Attr, EAGAIN, EINPROGRESS, EINVAL, NOTIFY_SIGNAL, NOTIFY_THREAD, READ, SigEvent, WRITE,
    aio_read, aio_suspend, aio_write, attributes,
    caller::{self, Cells},
    free, gate, heap, malloc, pthread_create, queue_signal, set_errno, visible_status,
};
use core::{ffi::c_void, mem::transmute, ptr::null_mut, sync::atomic::Ordering::Acquire};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::PointsTo;
use vstd::{
    prelude::*,
    raw_ptr::{Dealloc, PointsToRaw, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
struct Held;
/// The same.
#[cfg(not(verus_keep_ghost))]
pub(super) struct Rights;

verus! {

const EIO: i32 = 5;

/// Header of a block that also has `count` pointers to control blocks.
struct Batch {
    event: Option<SigEvent>,
    count: usize,
}
global layout Batch is size == 80, align == 8;
const HEADER: usize = 80;

/// What the C caller gives with a control block: the only right to submit it, and after that
/// the right to look at it until this code has seen the end of the operation.
#[verifier::external_body]
pub(super) tracked struct Operation {}

#[cfg(verus_keep_ghost)]
impl Operation {
    pub(super) uninterp spec fn control(self) -> *mut Aiocb;

    /// Nobody submitted it yet.
    pub(super) uninterp spec fn idle(self) -> bool;
}

/// What the C caller gives with an event: its function may be called with its value one time,
/// and the attributes for the thread are null or have a value until then.
#[verifier::external_body]
pub(super) tracked struct Notice {}

#[cfg(verus_keep_ghost)]
impl Notice {
    pub(super) uninterp spec fn told(self) -> SigEvent;
}

/// The operations of the entries of a list.
#[cfg(verus_keep_ghost)]
pub(super) tracked struct Rights {
    pub(super) tracked map: Map<int, Operation>,
}

#[cfg(verus_keep_ghost)]
impl Rights {
    /// Each entry from `first` on is null or has its right.
    pub(super) open spec fn cover(self, cells: Cells<*mut Aiocb>, first: int, end: int, idle: bool) -> bool {
        forall|i: int| #![trigger cells.map[i]] #![trigger self.map[i]] first <= i < end && cells.map[i].value()@.addr != 0 ==>
            self.map.dom().contains(i) && self.map[i].control() == cells.map[i].value() && self.map[i].idle() == idle
    }
}

/// The first `n` entries are the same.
spec fn copied(to: Cells<*mut Aiocb>, from: Cells<*mut Aiocb>, n: int) -> bool {
    forall|i: int| #![trigger to.map[i]] #![trigger from.map[i]] 0 <= i < n ==> to.map[i].value() == from.map[i].value()
}

spec fn entries_of(at: *mut Batch) -> *mut *mut Aiocb {
    at.with_addr((at@.addr + HEADER) as usize) as *mut *mut Aiocb
}

/// The memory of a batch and the right to free it, and what the C caller gave with it.
#[cfg(verus_keep_ghost)]
tracked struct Held {
    tracked head: PointsTo<Batch>,
    tracked list: Cells<*mut Aiocb>,
    tracked right: Dealloc,
    tracked rights: Rights,
    tracked notice: Option<Notice>,
}

#[cfg(verus_keep_ghost)]
impl Held {
    spec fn count(self) -> int {
        self.head.value().count as int
    }

    spec fn whole(self, at: *mut Batch) -> bool {
        &&& self.head.ptr() == at && self.head.is_init() && at@.addr != 0
        &&& at@.addr + HEADER + self.count() * 8 <= usize::MAX
        &&& holds(self.list, entries_of(at), self.count())
        &&& valued(self.list, self.count())
        &&& heap::frees(self.right, at, HEADER + self.count() * 8)
    }

    /// Everything was submitted, and what is not cleared has its right.
    spec fn submitted(self) -> bool {
        self.rights.cover(self.list, 0, self.count(), false)
    }

    spec fn tells(self) -> bool {
        self.head.value().event matches Some(e) ==> (self.notice matches Some(n) && n.told() == e)
    }
}

/// `malloc` of this library. The result is null, or the address of a new block without
/// a value, which is aligned for every type.
#[verifier::external_body]
#[inline(always)]
fn obtain(size: usize) -> (r: (*mut Batch, Tracked<heap::Fresh<PointsToRaw>>))
    requires 0 < size,
    ensures r.0@.addr != 0 ==> {
        &&& r.0@.addr % heap::ALIGNMENT == 0
        &&& r.1@ is Some && heap::frees((r.1@->0).1, r.0, size as int)
        &&& (r.1@->0).0.is_range(r.0@.addr as int, size as int)
        &&& (r.1@->0).0.provenance() == r.0@.provenance
    },
{
    // SAFETY: `malloc` accepts every size.
    (unsafe { malloc(size) }.cast(), Tracked::assume_new())
}

/// `free` of this library. It takes all bytes of the block.
#[verifier::external_body]
#[inline(always)]
fn release(at: *mut Batch, Ghost(size): Ghost<int>, Tracked(bytes): Tracked<PointsToRaw>, Tracked(right): Tracked<Dealloc>)
    requires
        heap::frees(right, at, size), bytes.is_range(at@.addr as int, size), bytes.provenance() == at@.provenance,
{
    // SAFETY: the precondition is the right to free this live block.
    unsafe { free(at.cast()) }
}

/// The error of an operation, or `EINPROGRESS`. Any other answer uses up the right: from then
/// on the program may take the control block away.
#[verifier::external_body]
#[inline(always)]
fn outcome(cb: *mut Aiocb, Tracked(right): Tracked<Operation>) -> (r: (i32, Tracked<Option<Operation>>))
    requires cb@.addr != 0, right.control() == cb, !right.idle(),
    ensures r.0 == EINPROGRESS ==> r.1@ == Some(right),
{
    // SAFETY: the existing operation right keeps the atomic status field live.
    (visible_status(unsafe { (*cb).error.load(Acquire) }), Tracked::assume_new())
}

/// Sleeps until this operation is over. False says that a signal came before.
#[verifier::external_body]
#[inline(always)]
fn sleep(cb: &*mut Aiocb, Tracked(right): Tracked<&Operation>) -> bool
    requires cb@.addr != 0, right.control() == *cb, !right.idle(),
{
    // SAFETY: a list of one entry.
    unsafe { aio_suspend((&raw const *cb).cast(), 1, core::ptr::null()) == 0 }
}

/// Submits what the control block asks for. False is a failure. Other codes than those of
/// a read and a write do nothing. The right to submit is used up.
#[verifier::external_body]
#[inline(always)]
fn begin(cb: *mut Aiocb, Tracked(right): Tracked<Operation>) -> (r: (bool, Tracked<Option<Operation>>))
    requires cb@.addr != 0, right.control() == cb, right.idle(),
    ensures r.0 ==> (r.1@ matches Some(now) && now.control() == cb && !now.idle()),
{
    // SAFETY: the precondition.
    let started = unsafe {
        match (*cb).opcode {
            READ => aio_read(cb) == 0,
            WRITE => aio_write(cb) == 0,
            _ => true,
        }
    };
    (started, Tracked::assume_new())
}

/// Starts the thread that waits for the batch and frees it. Without a thread the batch
/// comes back.
#[verifier::external_body]
#[inline(always)]
fn delegate(at: *mut Batch, event: &SigEvent, Tracked(held): Tracked<Held>) -> (r: (bool, Tracked<Option<Held>>))
    requires held.whole(at), held.submitted(), held.tells(), held.head.value().event == Some(*event),
    ensures !r.0 ==> r.1@ == Some(held),
{
    let a: Attr = attributes(Some(event));
    let old = gate::block(gate::APP_SIGNALS);
    let mut thread = null_mut();
    // SAFETY: live attributes; the thread alone has the batch from here on.
    let failed = unsafe { pthread_create(&raw mut thread, &a, waiter, at.cast()) != 0 };
    gate::restore(old);
    (!failed, Tracked::assume_new())
}

/// Tells the program that an operation or a batch is over, as it asked for, one time.
#[verifier::external_body]
#[inline(always)]
pub(super) fn notify(event: &SigEvent, Tracked(notice): Tracked<Notice>)
    requires notice.told() == *event,
{
    if event.notify == NOTIFY_THREAD {
        // SAFETY: null, or the function of the C caller, with the value that it asked for.
        unsafe {
            if let Some(f) = transmute::<*mut u8, Option<unsafe extern "C" fn(*mut u8)>>(event.function) {
                f(event.value);
            }
        }
    } else if event.notify == NOTIFY_SIGNAL {
        queue_signal(event);
    }
}

/// The size and the alignment of an entry.
proof fn entry()
    ensures caller::width::<*mut Aiocb>() == 8, vstd::layout::align_of::<*mut Aiocb>() == 8,
{
    broadcast use vstd::layout::layout_of_references_and_pointers_for_sized_types;
    caller::layouts();
    assert(vstd::layout::align_of::<*mut Aiocb>() == vstd::layout::align_of::<*mut u8>());
}

/// Whether one of these operations is over.
///
/// # Safety
/// The preconditions, for a caller that is not proved.
#[inline(always)]
pub(super) unsafe fn finished(list: *const *mut Aiocb, count: usize, Tracked(cells): Tracked<&Cells<*mut Aiocb>>, Tracked(rights): Tracked<Rights>)
    -> bool
    requires
        holds(*cells, list as *mut *mut Aiocb, count as int), valued(*cells, count as int),
        rights.cover(*cells, 0, count as int, false),
{
    let tracked mut rights = rights;
    let mut i = 0;
    while i < count
        invariant
            i <= count, holds(*cells, list as *mut *mut Aiocb, count as int), valued(*cells, count as int),
            rights.cover(*cells, i as int, count as int, false),
        decreases count - i,
    {
        let cb = *caller::look(list, i, Ghost(count as int), Tracked(cells));
        if cb.addr() != 0 {
            let tracked right = rights.map.tracked_remove(i as int);
            if outcome(cb, Tracked(right)).0 != EINPROGRESS {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// A block with a copy of the list.
#[inline(always)]
fn gather(event: Option<SigEvent>, list: *const *mut Aiocb, count: usize, Tracked(from): Tracked<&Cells<*mut Aiocb>>)
    -> (r: Option<(*mut Batch, Tracked<Held>)>)
    requires
        count <= i32::MAX, holds(*from, list as *mut *mut Aiocb, count as int), valued(*from, count as int),
    ensures
        r matches Some((at, held)) ==> held@.whole(at) && held@.count() == count
            && held@.head.value().event == event && copied(held@.list, *from, count as int),
{
    broadcast use {vstd::raw_ptr::group_raw_ptr_axioms, vstd::set_lib::range_set_properties};
    let size = HEADER + count * 8;
    let (at, Tracked(memory)) = obtain(size);
    let start = at.addr();
    // No block ends at the last address.
    if start == 0 || start > usize::MAX - size {
        return None;
    }
    proof { entry(); heap::aligned(start as int, 8); }
    let tracked (memory, right) = memory.tracked_unwrap();
    let tracked (left, rest) = memory.split(Set::<int>::range(start as int, start + HEADER));
    assert(rest.dom() =~= Set::<int>::range(start + HEADER, start + size));
    let tracked mut head = left.into_typed::<Batch>(start);
    let to = at.with_addr(start + HEADER) as *mut *mut Aiocb;
    let tracked mut cells = Cells { map: heap::elements::<*mut Aiocb>(rest, to, 0, count as int) };
    assert(holds(cells, to, count as int));
    ptr_mut_write(at, Tracked(&mut head), Batch { event, count });
    let mut i = 0;
    while i < count
        invariant
            i <= count, holds(*from, list as *mut *mut Aiocb, count as int), valued(*from, count as int),
            holds(cells, to, count as int), valued(cells, i as int), copied(cells, *from, i as int),
        decreases count - i,
    {
        let cb = *caller::look(list, i, Ghost(count as int), Tracked(from));
        let ghost before = cells;
        caller::put(to, i, cb, Ghost(count as int), Tracked(&mut cells));
        assert forall|j: int| #![trigger cells.map[j]] 0 <= j <= i implies cells.map[j].is_init()
            && cells.map[j].value() == from.map[j].value() by {
            if j < i { assert(cells.map[j] == before.map[j]); }
        }
        i += 1;
    }
    let tracked rights = Rights { map: Map::tracked_empty() };
    Some((at, Tracked(Held { head, list: cells, right, rights, notice: None })))
}

/// Frees a batch.
#[inline(always)]
fn discard(at: *mut Batch, Tracked(held): Tracked<Held>)
    requires held.whole(at),
{
    let ghost n = held.count();
    let ghost size = HEADER + n * 8;
    let tracked bytes;
    let tracked Held { mut head, list, right, .. } = held;
    proof {
        broadcast use {vstd::raw_ptr::group_raw_ptr_axioms, vstd::set_lib::range_set_properties};
        entry();
        let to = entries_of(at);
        let tracked mut map = list.map;
        let keys = Set::<int>::range(0, n);
        assert(keys.subset_of(map.dom()));
        let tracked part = map.tracked_remove_keys(keys);
        assert(part.dom() =~= keys);
        assert forall|i: int| 0 <= i < n implies (#[trigger] part[i]).ptr() == heap::place(to, i) by {
            assert(keys.contains(i));
            assert(list.map[i].ptr() == caller::place(to, i));
        }
        let tracked rest = heap::bytes::<*mut Aiocb>(part, to, n);
        head.leak_contents();
        bytes = head.into_raw().join(rest);
        assert(bytes.dom() =~= Set::<int>::range(at@.addr as int, at@.addr + size));
    }
    release(at, Ghost(size), Tracked(bytes), Tracked(right));
}

/// Waits for the whole batch. Finished entries are cleared. The result is 0, `EIO` if one
/// failed, or -1 with the error in `errno`. The operations end when the kernel is done
/// with them.
#[verifier::exec_allows_no_decreases_clause]
fn wait(at: *mut Batch, Tracked(held): Tracked<&mut Held>) -> i32
    requires old(held).whole(at), old(held).submitted(),
    ensures final(held).whole(at), final(held).head == old(held).head, final(held).notice == old(held).notice,
{
    let count = ptr_ref(at, Tracked(&held.head)).count;
    let list = at.with_addr(at.addr() + HEADER) as *mut *mut Aiocb;
    let mut failed = false;
    let mut i = 0;
    proof { entry(); }
    loop
        invariant
            held.whole(at), held.submitted(), held.count() == count, list == entries_of(at), i <= count,
            held.head == old(held).head, held.notice == old(held).notice,
    {
        while i < count
            invariant
                held.whole(at), held.submitted(), held.count() == count, list == entries_of(at), i <= count,
                held.head == old(held).head, held.notice == old(held).notice,
            ensures
                i < count ==> held.list.map[i as int].value()@.addr != 0,
            decreases count - i,
        {
            let cb = *caller::look(list, i, Ghost(count as int), Tracked(&held.list));
            if cb.addr() != 0 {
                let tracked right = held.rights.map.tracked_remove(i as int);
                let (e, Tracked(right)) = outcome(cb, Tracked(right));
                if e == EINPROGRESS {
                    proof { held.rights.map.tracked_insert(i as int, right.tracked_unwrap()); }
                    break;
                }
                failed = failed || e != 0;
                let ghost before = held.list;
                caller::put(list, i, null_mut(), Ghost(count as int), Tracked(&mut held.list));
                assert forall|j: int| #![trigger held.list.map[j]] 0 <= j < count implies held.list.map[j].is_init()
                    && (held.list.map[j].value()@.addr != 0 ==> j != i && held.list.map[j] == before.map[j]) by {
                    if j != i { assert(held.list.map[j] == before.map[j]); }
                }
            }
            i += 1;
        }
        if i == count {
            break;
        }
        // Only the first unfinished entry matters for progress.
        let unfinished = caller::look(list, i, Ghost(count as int), Tracked(&held.list));
        if !sleep(unfinished, Tracked(held.rights.map.tracked_borrow(i as int))) {
            return -1;
        }
    }
    if failed { EIO } else { 0 }
}

/// The work of the helper thread, with what `delegate` was given.
///
/// # Safety
/// The preconditions, for a caller that is not proved.
#[inline(always)]
unsafe fn attend(at: *mut Batch, Tracked(held): Tracked<Held>)
    requires held.whole(at), held.submitted(), held.tells(),
{
    let tracked mut held = held;
    wait(at, Tracked(&mut held));
    let event = ptr_ref(at, Tracked(&held.head)).event;
    let tracked mut notice = None;
    proof { vstd::modes::tracked_swap(&mut held.notice, &mut notice); }
    discard(at, Tracked(held));
    if let Some(event) = event {
        notify(&event, Tracked(notice.tracked_unwrap()));
    }
}

/// The result is 0, an error, or -1 with the error in `errno`.
///
/// # Safety
/// The preconditions, for a caller that is not proved.
#[inline(always)]
unsafe fn submit(
    mode: i32,
    list: *const *mut Aiocb,
    count: i32,
    event: *const SigEvent,
    Tracked(given): Tracked<&Cells<*mut Aiocb>>,
    Tracked(asked): Tracked<&Cells<SigEvent>>,
    Tracked(rights): Tracked<(Rights, Notice)>,
) -> i32
    requires
        count > 0 ==> holds(*given, list as *mut *mut Aiocb, count as int) && valued(*given, count as int)
            && rights.0.cover(*given, 0, count as int, true),
        event@.addr != 0 ==> holds(*asked, event as *mut SigEvent, 1) && valued(*asked, 1)
            && rights.1.told() == asked.map[0].value(),
{
    if count < 0 {
        return EINVAL;
    }
    let count = count as usize;
    proof { entry(); }
    let tracked (mut rights, notice) = rights;
    let tracked mut now = Rights { map: Map::tracked_empty() };
    // SIGEV_NONE is 1. Only waiting or notification needs the batch.
    let mut wanted = None;
    if event.addr() != 0 {
        let event = *caller::look(event, 0, Ghost(1), Tracked(asked));
        if event.notify != 1 {
            wanted = Some(event);
        }
    }
    let mut batch = None;
    if mode == 0 || wanted.is_some() {
        batch = gather(wanted, list, count, Tracked(given));
        if batch.is_none() {
            return EAGAIN;
        }
    }
    let mut i = 0;
    while i < count
        invariant
            i <= count, count > 0 ==> holds(*given, list as *mut *mut Aiocb, count as int), valued(*given, count as int),
            rights.cover(*given, i as int, count as int, true), now.cover(*given, 0, i as int, false),
            batch matches Some((at, held)) ==> held@.whole(at) && held@.count() == count
                && held@.head.value().event == wanted && copied(held@.list, *given, count as int),
            batch is None ==> mode != 0 && wanted is None,
        decreases count - i,
    {
        let cb = *caller::look(list, i, Ghost(count as int), Tracked(given));
        if cb.addr() != 0 {
            let tracked right = rights.map.tracked_remove(i as int);
            let (started, Tracked(right)) = begin(cb, Tracked(right));
            if !started {
                if let Some((at, held)) = batch {
                    discard(at, held);
                }
                return EAGAIN;
            }
            proof { now.map.tracked_insert(i as int, right.tracked_unwrap()); }
        }
        i += 1;
    }
    let Some((at, held)) = batch else {
        return 0;
    };
    let Tracked(mut held) = held;
    proof {
        held.rights = now;
        held.notice = Some(notice);
    }
    if mode == 0 {
        let r = wait(at, Tracked(&mut held));
        discard(at, Tracked(held));
        return r;
    }
    if let Some(event) = &wanted {
        let (started, Tracked(back)) = delegate(at, event, Tracked(held));
        if !started {
            discard(at, Tracked(back.tracked_unwrap()));
            return EAGAIN;
        }
    }
    0
}

}

unsafe extern "C" fn waiter(arg: *mut c_void) -> *mut c_void {
    // SAFETY: `delegate` gave the batch to this thread alone, which runs once.
    unsafe { attend(arg.cast(), Tracked::assume_new()) };
    null_mut()
}

/// # Safety
/// `list` holds `count` null or valid control blocks, each once and with no operation in progress.
/// They stay valid until completion, and with a notification until that; `event` is null or readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lio_listio(
    mode: i32,
    list: *const *mut Aiocb,
    count: i32,
    event: *const SigEvent,
) -> i32 {
    // SAFETY: the promise of the C caller, once for this call.
    let e = unsafe {
        submit(
            mode,
            list,
            count,
            event,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Tracked::assume_new(),
        )
    };
    if e > 0 {
        set_errno(e);
        return -1;
    }
    e
}
