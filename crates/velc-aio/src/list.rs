//! `lio_listio`: submit a list, then wait here or in a helper thread. The ghost state has
//! the right to the block that keeps a copy of the list meanwhile.
#[cfg(verus_keep_ghost)]
use super::caller::{holds, pointing, valued};
use super::{
    Aiocb, Attr, EAGAIN, EINPROGRESS, EINVAL, NOTIFY_SIGNAL, NOTIFY_THREAD, READ, SigEvent, WRITE,
    aio_error, aio_read, aio_suspend, aio_write, attributes,
    caller::{self, Cells},
    free, gate, heap, malloc, pthread_create, queue_signal, set_errno,
};
use core::{ffi::c_void, mem::transmute, ptr::null_mut};
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::PointsTo;
use vstd::{
    prelude::*,
    raw_ptr::{Dealloc, PointsToRaw, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
struct Held;

verus! {

const EIO: i32 = 5;

/// Header of a block that also has `count` pointers to control blocks.
struct Batch {
    event: Option<SigEvent>,
    count: usize,
}
global layout Batch is size == 80, align == 8;
const HEADER: usize = 80;

/// The C caller promised that a control block is here until its operation is over.
uninterp spec fn live(cb: *mut Aiocb) -> bool;

/// Each of these entries is null or a control block of the caller.
spec fn promised(cells: Cells<*mut Aiocb>, n: int) -> bool {
    forall|i: int| #![trigger cells.map[i]] 0 <= i < n && cells.map[i].value()@.addr != 0 ==> live(cells.map[i].value())
}

spec fn entries_of(at: *mut Batch) -> *mut *mut Aiocb {
    at.with_addr((at@.addr + HEADER) as usize) as *mut *mut Aiocb
}

/// The memory of a batch and the right to free it.
#[cfg(verus_keep_ghost)]
tracked struct Held {
    tracked head: PointsTo<Batch>,
    tracked list: Cells<*mut Aiocb>,
    tracked right: Dealloc,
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
        &&& valued(self.list, self.count()) && promised(self.list, self.count())
        &&& heap::frees(self.right, at, HEADER + self.count() * 8)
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

/// The list of the C caller.
///
/// # Safety
/// `list` has `count` entries, which nobody changes during `'a`. Each is null or a control
/// block that stays valid until its operation is over.
#[verifier::external_body]
#[inline(always)]
unsafe fn listed<'a>(list: *const *mut Aiocb, count: usize) -> (r: Tracked<&'a Cells<*mut Aiocb>>)
    requires caller::lendable(list as *mut *mut Aiocb, count as int),
    ensures
        holds(*r@, list as *mut *mut Aiocb, count as int), valued(*r@, count as int),
        promised(*r@, count as int),
{
    let _ = (list, count);
    Tracked::assume_new()
}

/// The error of an operation, or `EINPROGRESS`.
#[verifier::external_body]
#[inline(always)]
fn outcome(cb: *mut Aiocb) -> i32
    requires cb@.addr != 0, live(cb),
{
    // SAFETY: the precondition.
    unsafe { aio_error(cb) }
}

/// Sleeps until this operation is over. False says that a signal came before.
#[verifier::external_body]
#[inline(always)]
fn sleep(cb: &*mut Aiocb) -> bool
    requires cb@.addr != 0, live(*cb),
{
    // SAFETY: a list of one entry.
    unsafe { aio_suspend((&raw const *cb).cast(), 1, core::ptr::null()) == 0 }
}

/// Submits what the control block asks for. False is a failure. Other codes than those of
/// a read and a write do nothing.
#[verifier::external_body]
#[inline(always)]
fn begin(cb: *mut Aiocb) -> bool
    requires cb@.addr != 0, live(cb),
{
    // SAFETY: the precondition.
    unsafe {
        match (*cb).opcode {
            READ => aio_read(cb) == 0,
            WRITE => aio_write(cb) == 0,
            _ => true,
        }
    }
}

/// Starts the thread that waits for the batch and frees it. Without a thread the batch
/// comes back.
#[verifier::external_body]
#[inline(always)]
fn delegate(at: *mut Batch, event: &SigEvent, Tracked(held): Tracked<Held>) -> (r: (bool, Tracked<Option<Held>>))
    requires held.whole(at),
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

/// What `delegate` gave to this thread.
///
/// # Safety
/// `at` is the batch that `delegate` was given, unchanged, and this is called once.
/// The `requires` cannot say so and only asks for an address other than 0, but
/// `whole(at)` also bounds the address: from any other `at`, false follows.
#[verifier::external_body]
#[inline(always)]
unsafe fn taken(at: *mut Batch) -> (r: Tracked<Held>)
    requires at@.addr != 0,
    ensures r@.whole(at),
{
    let _ = at;
    Tracked::assume_new()
}

/// Tells the program that an operation or a batch is over, as it asked for.
#[verifier::external_body]
#[inline(always)]
pub(super) fn notify(event: &SigEvent) {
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
/// As for `listed`.
#[inline(always)]
pub(super) unsafe fn finished(list: *const *mut Aiocb, count: usize) -> bool
    requires count > 0 ==> pointing(list as *mut *mut Aiocb) && list@.addr + count * 8 <= usize::MAX,
{
    proof { entry(); }
    let Tracked(cells) = unsafe { listed(list, count) };
    let mut i = 0;
    while i < count
        invariant
            i <= count, holds(*cells, list as *mut *mut Aiocb, count as int), valued(*cells, count as int),
            promised(*cells, count as int),
        decreases count - i,
    {
        let cb = *caller::look(list, i, Ghost(count as int), Tracked(cells));
        if cb.addr() != 0 && outcome(cb) != EINPROGRESS {
            return true;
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
        promised(*from, count as int),
    ensures r matches Some((at, held)) ==> held@.whole(at) && held@.count() == count,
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
            promised(*from, count as int), holds(cells, to, count as int), valued(cells, i as int),
            promised(cells, i as int),
        decreases count - i,
    {
        let cb = *caller::look(list, i, Ghost(count as int), Tracked(from));
        let ghost before = cells;
        caller::put(to, i, cb, Ghost(count as int), Tracked(&mut cells));
        assert forall|j: int| #![trigger cells.map[j]] 0 <= j <= i implies cells.map[j].is_init()
            && (cells.map[j].value()@.addr != 0 ==> live(cells.map[j].value())) by {
            if j < i { assert(cells.map[j] == before.map[j]); }
        }
        i += 1;
    }
    Some((at, Tracked(Held { head, list: cells, right })))
}

/// Frees a batch.
#[inline(always)]
fn discard(at: *mut Batch, Tracked(held): Tracked<Held>)
    requires held.whole(at),
{
    let ghost n = held.count();
    let ghost size = HEADER + n * 8;
    let tracked bytes;
    let tracked Held { mut head, list, right } = held;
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
    requires old(held).whole(at),
    ensures final(held).whole(at),
{
    let count = ptr_ref(at, Tracked(&held.head)).count;
    let list = at.with_addr(at.addr() + HEADER) as *mut *mut Aiocb;
    let mut failed = false;
    let mut i = 0;
    proof { entry(); }
    loop
        invariant
            held.whole(at), held.count() == count, list == entries_of(at), i <= count,
    {
        while i < count
            invariant_except_break held.whole(at), held.count() == count, list == entries_of(at), i <= count,
            ensures
                held.whole(at), held.count() == count, i <= count,
                i < count ==> held.list.map[i as int].value()@.addr != 0,
            decreases count - i,
        {
            let cb = *caller::look(list, i, Ghost(count as int), Tracked(&held.list));
            if cb.addr() != 0 {
                let e = outcome(cb);
                if e == EINPROGRESS {
                    break;
                }
                failed = failed || e != 0;
                let ghost before = held.list;
                caller::put(list, i, null_mut(), Ghost(count as int), Tracked(&mut held.list));
                assert forall|j: int| #![trigger held.list.map[j]] 0 <= j < count implies held.list.map[j].is_init()
                    && (held.list.map[j].value()@.addr != 0 ==> live(held.list.map[j].value())) by {
                    if j != i { assert(held.list.map[j] == before.map[j]); }
                }
            }
            i += 1;
        }
        if i == count {
            break;
        }
        // Only the first unfinished entry matters for progress.
        if !sleep(caller::look(list, i, Ghost(count as int), Tracked(&held.list))) {
            return -1;
        }
    }
    if failed { EIO } else { 0 }
}

/// The work of the helper thread.
///
/// # Safety
/// As for `taken`.
#[inline(always)]
unsafe fn attend(at: *mut Batch)
    requires at@.addr != 0,
{
    let Tracked(mut held) = unsafe { taken(at) };
    wait(at, Tracked(&mut held));
    let event = ptr_ref(at, Tracked(&held.head)).event;
    discard(at, Tracked(held));
    if let Some(event) = event {
        notify(&event);
    }
}

/// The result is 0, an error, or -1 with the error in `errno`.
///
/// # Safety
/// As for `lio_listio`.
#[inline(always)]
unsafe fn submit(mode: i32, list: *const *mut Aiocb, count: i32, event: *const SigEvent) -> i32
    requires
        count > 0 ==> list@.addr != 0 && list@.addr % 8 == 0 && list@.addr + count * 8 <= usize::MAX,
        event@.addr != 0 ==> event@.addr as int % vstd::layout::align_of::<SigEvent>() as int == 0
            && event@.addr + vstd::layout::size_of::<SigEvent>() <= usize::MAX,
{
    if count < 0 {
        return EINVAL;
    }
    let count = count as usize;
    proof { entry(); }
    // SAFETY: the promise of the C caller.
    let Tracked(given) = unsafe { listed(list, count) };
    // SIGEV_NONE is 1. Only waiting or notification needs the batch.
    let mut wanted = None;
    if event.addr() != 0 {
        // SAFETY: as above.
        let Tracked(one) = unsafe { caller::show(event, 1) };
        let event = *caller::look(event, 0, Ghost(1), Tracked(one));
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
            i <= count, holds(*given, list as *mut *mut Aiocb, count as int), valued(*given, count as int),
            promised(*given, count as int), batch matches Some((at, held)) ==> held@.whole(at),
            batch is None ==> mode != 0 && wanted is None,
        decreases count - i,
    {
        let cb = *caller::look(list, i, Ghost(count as int), Tracked(given));
        if cb.addr() != 0 && !begin(cb) {
            if let Some((at, held)) = batch {
                discard(at, held);
            }
            return EAGAIN;
        }
        i += 1;
    }
    let Some((at, held)) = batch else {
        return 0;
    };
    let Tracked(mut held) = held;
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
    // SAFETY: `delegate` gave the batch to this thread.
    unsafe { attend(arg.cast()) };
    null_mut()
}

/// # Safety
/// `list` holds `count` null or valid control blocks that stay valid until
/// completion; `event` is null or readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lio_listio(
    mode: i32,
    list: *const *mut Aiocb,
    count: i32,
    event: *const SigEvent,
) -> i32 {
    // SAFETY: the promise of the C caller.
    let e = unsafe { submit(mode, list, count, event) };
    if e > 0 {
        set_errno(e);
        return -1;
    }
    e
}
