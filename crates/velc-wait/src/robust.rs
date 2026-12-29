//! Native x86-64 robust-lock ownership. Link nodes are embedded in the mutex;
//! only the owning thread mutates its list, and every in-flight transfer is
//! published to Linux before changing the owner. Lifetime/atomic/futex and
//! kernel death processing are ABI boundaries, not a proof of their effects.
use super::{
    Mutex, Timespec, exit_wakes, futex_error, mark_and_wait, mutex_type, owned,
    owner::{self, Look},
    pi::{kernel, wait_deadline},
    raw, recurse_release, recurse_update,
    seen::{self, Body, Comer},
    tid, timespec_error, unlock_wakes, vm, wait_retry, wake_at,
};
#[cfg(verus_keep_ghost)]
use super::{
    owner::{Found, Stage, about, became, left_word, may_go},
    proof::word::unsigned,
    seen::{able, came, fit, moored, wider},
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    mem::{align_of, offset_of, size_of},
    ptr,
    sync::atomic::{
        AtomicIsize, AtomicUsize,
        Ordering::{Relaxed, Release, SeqCst},
    },
};
use vstd::prelude::*;
verus! {
#[repr(C)]
struct Head {
    next: AtomicUsize,
    offset: AtomicIsize,
    pending: AtomicUsize,
}
}
const _: () = assert!(
    size_of::<Head>() == 24
        && align_of::<Head>() == 8
        && offset_of!(Mutex, next) == 32
        && offset_of!(Mutex, prev) == 24
        && offset_of!(Mutex, held) == 4
);
const DIED: u32 = 0x40000000;
verus! {
const INVALID: u32 = 0x7fffffff;
}
global_asm!(".hidden __velc_robust_cleanup");
verus! {
#[inline(always)]
fn decision(v:u32, me:u32, kind:u32)->(r:u32)
 requires 0<me<0x3fffffffu32,kind<=2
 ensures r<=3, (r==0)==((v&0x3fffffffu32)==0),
         (r==1)==((v&0x3fffffffu32)==me && kind==1),
         (r==2)==((v&0x3fffffffu32)==0x3fffffffu32),
         r==3 ==> (v&0x3fffffffu32)!=0 && (v&0x3fffffffu32)!=0x3fffffffu32
{ let own=v&0x3fffffff;if own==0{0}else if own==me && kind==1{1}else if own==0x3fffffff{2}else{3} }
#[inline(always)]
fn claim(v:u32,me:u32,waiting:bool)->(r:u32)
 requires 0<me<0x3fffffffu32,(v&0x3fffffffu32)==0
 ensures (r&0x3fffffffu32)==me,(r&0x40000000u32)==(v&0x40000000u32),
         (r&0x80000000u32!=0) == waiting
{let r=me|(v&0x40000000)|if waiting{0x80000000u32}else{0u32};
 assert((r&0x3fffffffu32)==me && (r&0x40000000u32)==(v&0x40000000u32) && ((r&0x80000000u32!=0)==waiting)) by(bit_vector)
 requires 0<me<0x3fffffffu32,r==me|(v&0x40000000u32)|if waiting{0x80000000u32}else{0u32};r}
#[inline(always)]
fn release_word(v:u32)->(r:u32)
 ensures r==if (v&0x40000000u32)!=0 {0x7fffffffu32}else{0u32}
{if v&0x40000000!=0{0x7fffffff}else{0}}
#[inline(always)]
fn consistency(kind:u32,v:u32,me:u32)->(r:i32)
 ensures r==if (kind&4u32)==0 || (v&0x3fffffffu32)==0 || (v&0x40000000u32)==0 {22i32}
            else if (v&0x3fffffffu32)!=me {1i32}else{0i32}
{if kind&4==0 || v&0x3fffffff==0 || v&0x40000000==0 {22}else if v&0x3fffffff!=me {1}else{0}}
#[inline(always)]
fn consistent_word(v:u32)->(r:u32)
 ensures (r&0x40000000u32)==0,(r&0xbfffffffu32)==(v&0xbfffffffu32)
{assert(((v&0xbfffffffu32)&0x40000000u32)==0u32 && ((v&0xbfffffffu32)&0xbfffffffu32)==(v&0xbfffffffu32)) by(bit_vector);
 v&0xbfffffff}
#[inline(always)]
#[allow(clippy::manual_is_multiple_of)]
fn object_from_node(n:usize)->(r:Option<usize>)
 ensures r.is_some() <==> n>=32 && n%8==0 && n as int+8<=usize::MAX,
         r.is_some() ==> r.unwrap() as int+32==n && r.unwrap()%8==0 &&
             r.unwrap() as int+40<=usize::MAX && r.unwrap() as int+4==n as int-28
{if n<32 || n%8!=0 || n>usize::MAX-8{None}else{Some(n-32)}}
#[inline(always)]
fn boundary_offset()->(n:isize)
 ensures n as int + 32int==4int
{-28}
}
#[inline(always)]
fn head() -> *mut Head {
    let tp: *mut u8;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {},fs:[0]",out(reg)tp,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tp = crate::arch::thread_record();
        }
        tp.add(136).cast()
    }
}
/// The offset of a list that the kernel refused. It then learns nothing when the
/// process ends, but a thread that ends still finds its mutexes.
const REFUSED: isize = 1;
#[inline(always)]
fn register(h: &Head) {
    if h.offset.load(SeqCst) != 0 {
        return;
    }
    register_head(h);
}

// Only the first registration in a thread needs the syscall.
#[inline(never)]
fn register_head(h: &Head) {
    // Registration can fail. Keep the userspace drain even on that path.
    core::hint::black_box(__velc_robust_cleanup as *const ());
    // A successful registration cannot precede kernel visibility of the offset.
    h.offset.store(boundary_offset(), SeqCst);
    let n = futex_error(raw(
        273,
        (h as *const Head).expose_provenance(),
        size_of::<Head>(),
        0,
        0,
        0,
        0,
    ));
    if n != 0 {
        h.offset.store(REFUSED, SeqCst);
    }
}
#[inline(always)]
fn word(a: usize) -> *mut AtomicUsize {
    ptr::with_exposed_provenance_mut(a)
}
#[inline(always)]
fn link(h: &Head, m: &Mutex, node: usize) {
    let first = h.next.load(Relaxed);
    let root = (&h.next as *const AtomicUsize).expose_provenance();
    m.next.store(first, Release);
    m.prev.store(root, Release);
    if first != root {
        unsafe {
            (*word(first).sub(1)).store(node, Release);
        }
    }
    h.next.store(node, Release);
    h.pending.store(0, Release);
}
#[inline(always)]
fn unlink(h: &Head, m: &Mutex) {
    let first = m.next.load(Relaxed);
    let prev = m.prev.load(Relaxed);
    let root = (&h.next as *const AtomicUsize).expose_provenance();
    unsafe {
        (*word(prev)).store(first, Release);
        if first != root {
            (*word(first).sub(1)).store(prev, Release);
        }
    }
}
/// A recursive, error-checking or priority-inheriting mutex that is not robust gets into
/// the list too.
/// If the thread ends first, the mutex stays locked for ever, and `give_up_all`
/// removes the number of the thread, which a later one can have.
#[inline(always)]
pub(super) fn note(m: &Mutex) {
    // SAFETY: the list of this thread.
    let h = unsafe { &*head() };
    if m.kind & 128 != 0 {
        register(h);
    }
    link(h, m, (&m.next as *const AtomicUsize).expose_provenance());
}
/// The thread is about to give such a mutex back.
#[inline(always)]
pub(super) fn forget(m: &Mutex) {
    // SAFETY: as above.
    unlink(unsafe { &*head() }, m);
}
#[inline(always)]
pub(super) fn lock(m: &Mutex, try_only: bool, ts: *const Timespec) -> i32 {
    let (kind, shared) = mutex_type(m.kind);
    let me = tid();
    if me == 0 || me >= 0x3fffffff {
        return 11;
    }
    let h = unsafe { &*head() };
    register(h);
    let node = (&m.next as *const AtomicUsize).expose_provenance();
    let mut resumed = false;
    loop {
        let old = m.held.load(SeqCst);
        match decision(old, me, kind) {
            0 => {
                h.pending.store(node, SeqCst);
                let new = claim(old, me, resumed || m.waiters.load(SeqCst) != 0);
                if m.held.compare_exchange(old, new, SeqCst, SeqCst).is_ok() {
                    m.recurse.store(0, SeqCst);
                    link(h, m, node);
                    return if old & DIED != 0 { 130 } else { 0 };
                }
                h.pending.store(0, SeqCst);
                continue;
            }
            1 => {
                let Some(depth) = recurse_update(m.recurse.load(SeqCst)) else {
                    return 11;
                };
                m.recurse.store(depth, SeqCst);
                return 0;
            }
            2 => return 131,
            _ => {}
        }
        if try_only {
            return 16;
        }
        if kind == 2 && owned(old, me) {
            return 35;
        }
        resumed = true;
        m.waiters.fetch_add(1, SeqCst);
        let e = mark_and_wait(&m.held, old, ts, 0, shared);
        m.waiters.fetch_sub(1, SeqCst);
        if !wait_retry(e) {
            return e;
        }
    }
}
verus! {
/// A thread that keeps the mappings while it gives a mutex back.
type Guest = Option<Tracked<vm::guests::Guest>>;

spec fn stays(guest: Guest, shared: bool) -> bool {
    shared == guest is Some && (shared ==> guest->0@.id() == vm::names().guests)
}

/// The list of this thread, which Linux reads if the thread dies.
#[verifier::external_body]
#[inline(always)]
fn own_list<'a>() -> &'a Head {
    // SAFETY: it is part of the record of the thread.
    unsafe { &*head() }
}

/// The address of the word with this number.
uninterp spec fn address_of(word: int) -> usize;

/// The next owner of a shared mutex can unmap it at once, so the mappings stay until the
/// guest leaves.
#[inline(always)]
fn stay(shared: bool, Tracked(body): Tracked<&mut Body>) -> (r: Guest)
    requires fit(*old(body)),
    ensures
        stays(r, shared), moored(final(body).eyes), wider(old(body).eyes, final(body).eyes), r is None ==> fit(*final(body)),
        final(body).hand == old(body).hand,
{
    if shared { Some(vm::enter(Tracked(body.call.tracked_take()), Tracked(&mut body.eyes))) } else { None }
}

/// The owner is about to give the mutex back: it is out of the list, and the pending
/// one for Linux if the process ends now. A guest keeps the memory of a shared one.
#[verifier::external_body]
#[inline(always)]
fn announce(h: &Head, m: &Mutex, Tracked(l): Tracked<&mut Look>, _guest: &Guest)
    requires may_go(*old(l), m), stays(*_guest, m.kind & 128 != 0),
    ensures became(*old(l), *final(l), Found { stage: Stage::Announced, pending: true, ..old(l).found() }),
{
    h.pending
        .store((&m.next as *const AtomicUsize).expose_provenance(), SeqCst);
    unlink(h, m);
}

#[verifier::external_body]
#[inline(always)]
fn address(m: &Mutex) -> (r: usize)
    ensures r == address_of(unsigned::id(&m.held)),
{
    m.held.as_ptr().expose_provenance()
}

/// Wakes the next owner, or all if nobody can get the mutex any more. The mutex may be gone.
#[verifier::external_body]
#[inline(always)]
fn call(target: usize, count: u32, shared: bool, Tracked(l): Tracked<&mut Look>)
    requires
        old(l).found().stage is Given, old(l).found().owed, target == address_of(old(l).found().word), shared == old(l).found().shared,
        count == if left_word(old(l).found().old) == 0x7fff_ffffu32 { 0x7fff_ffffu32 } else { 1 },
    ensures became(*old(l), *final(l), Found { woke: true, ..old(l).found() }),
{
    wake_at(target, count, shared);
}

/// Wakes somebody if the word had the mark or a thread was counted.
#[inline(always)]
fn tell(target: usize, new: u32, was: u32, waiting: u32, shared: bool, Tracked(l): Tracked<&mut Look>)
    requires
        old(l).found().stage is Given, target == address_of(old(l).found().word), shared == old(l).found().shared,
        new == left_word(old(l).found().old), !old(l).found().woke, old(l).found().owed == (was >= 0x8000_0000 || waiting != 0),
    ensures became(*old(l), *final(l), Found { woke: old(l).found().owed, ..old(l).found() }),
{
    if exit_wakes(unlock_wakes(was), waiting) {
        call(target, if new == INVALID { i32::MAX as u32 } else { 1 }, shared, Tracked(l));
    }
}

/// The mappings may go now.
#[inline(always)]
fn depart(guest: Guest, Tracked(body): Tracked<&mut Body>)
    requires stays(guest, guest is Some), moored(old(body).eyes), guest is None ==> fit(*old(body)),
    ensures fit(*final(body)), wider(old(body).eyes, final(body).eyes), final(body).hand == old(body).hand,
{
    if let Some(guest) = guest {
        let Tracked(call) = vm::leave(guest, Tracked(&mut body.eyes));
        proof { body.call = Some(call); }
    }
}

/// Both for a thread that ends: others can unmap the shared mutexes in its list as soon as
/// they are free.
#[inline(always)]
fn come(shared: bool, Tracked(comer): Tracked<Comer>) -> (r: (Guest, Tracked<Body>))
    requires came(comer),
    ensures stays(r.0, shared), moored(r.1@.eyes), r.0 is None ==> fit(r.1@), r.1@.hand is Some,
{
    let tracked mut body = comer.body;
    let guest = stay(shared, Tracked(&mut body));
    (guest, Tracked(body))
}

#[inline(always)]
fn go(guest: Guest, Tracked(body): Tracked<Body>)
    requires stays(guest, guest is Some), moored(body.eyes), guest is None ==> fit(body), body.hand is Some,
{
    let tracked mut body = body;
    depart(guest, Tracked(&mut body));
    assert(able(body));
}

/// Only the owner gives the mutex back, once it has given back each lock of a recursive
/// one.
#[inline(always)]
pub(super) fn unlock(m: &Mutex, Tracked(body): Tracked<&mut Body>) -> i32
    requires (m.kind & !140u32) <= 2, m.kind & 12 == 4, able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    release_listed(m, false, Tracked(body))
}

// Both robust kinds use the same ownership, depth, list and mapping protocol.
#[inline(never)]
fn release_listed(m: &Mutex, inherits: bool, Tracked(body): Tracked<&mut Body>) -> i32
    requires (m.kind & !140u32) <= 2, m.kind & 12 == (if inherits { 12u32 } else { 4u32 }), able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    let (kind, shared) = mutex_type(m.kind);
    let (old, Tracked(l)) = owner::look(m, SeqCst, Tracked(body.hand.tracked_take()));
    let tracked mut l = l;
    let me = owner::me(Tracked(&l));
    if !owned(old, me) {
        proof { body.hand = Some(l.rest(m)); }
        return 1;
    }
    let depth = if kind == 1 { owner::depth(m, SeqCst, Tracked(&mut l)) } else { 0 };
    if let Some(n) = recurse_release(depth) {
        owner::keep(m, n, SeqCst, Tracked(&mut l));
        proof { body.hand = Some(l.rest(m)); }
        return 0;
    }
    let h = own_list();
    let target = if inherits { 0 } else { address(m) };
    let guest = stay(shared, Tracked(body));
    announce(h, m, Tracked(&mut l), &guest);
    let new = release_word(old);
    if inherits {
        assert(m.kind & 12 == 12);
        if unlock_wakes(old) || !owner::leave_free(m, old, new, Tracked(&mut l)) {
            if new != 0 {
                owner::spoil(m, Tracked(&mut l));
            }
            hand_over(m, shared, Tracked(&mut l));
        }
        owner::settle(&h.pending, Tracked(&mut l));
    } else {
        assert(m.kind & 12 == 4);
        let waiting = owner::waiting(m, Tracked(&mut l));
        let was = owner::give(m, new, Tracked(&mut l));
        owner::settle(&h.pending, Tracked(&mut l));
        tell(target, new, was, waiting, shared, Tracked(&mut l));
    }
    depart(guest, Tracked(body));
    proof { body.hand = Some(l.rest(m)); }
    0
}
}
/// Robust and priority-inheriting: Linux owns the queue and hands the word to
/// the next owner with the died bit intact. A nonzero waiter count is the
/// marker, set before the kernel unlock, that the state is not recoverable.
pub(super) fn lock_inheriting(m: &Mutex, try_only: bool, ts: *const Timespec) -> i32 {
    let (kind, shared) = mutex_type(m.kind);
    let me = tid();
    if me == 0 || me >= 0x3fffffff {
        return 11;
    }
    let h = unsafe { &*head() };
    register(h);
    let node = (&m.next as *const AtomicUsize).expose_provenance();
    // The caller owns the word here; give it back if the state is lost.
    let acquired = |old: u32| {
        if m.waiters.load(SeqCst) != 0 {
            let _ = kernel(m, false, shared, ptr::null());
            h.pending.store(0, SeqCst);
            return 131;
        }
        m.recurse.store(0, SeqCst);
        link(h, m, node);
        if old & DIED != 0 { 130 } else { 0 }
    };
    let old = m.held.load(SeqCst);
    match decision(old, me, kind) {
        0 => {
            h.pending.store(node, SeqCst);
            let new = claim(old, me, false);
            if m.held.compare_exchange(old, new, SeqCst, SeqCst).is_ok() {
                return acquired(old);
            }
            h.pending.store(0, SeqCst);
            if m.waiters.load(SeqCst) != 0 {
                return 131;
            }
        }
        1 => {
            let Some(depth) = recurse_update(m.recurse.load(SeqCst)) else {
                return 11;
            };
            m.recurse.store(depth, SeqCst);
            return 0;
        }
        2 => return 131,
        _ => {}
    }
    if try_only {
        return 16;
    }
    if !ts.is_null() {
        let t = unsafe { &*ts };
        let e = timespec_error(t.sec, t.ns);
        if e != 0 {
            return e;
        }
    }
    h.pending.store(node, SeqCst);
    let e = loop {
        let e = kernel(m, true, shared, ts);
        if e != 4 {
            break e;
        }
    };
    if e == 0 {
        return acquired(m.held.load(SeqCst));
    }
    h.pending.store(0, SeqCst);
    // The kernel reports a relock, or an owner that vanished without a robust
    // list. Neither can ever be granted, so wait for the deadline as musl does.
    if e == 3 || (e == 35 && kind != 2) {
        return wait_deadline(ts);
    }
    e
}
verus! {
/// Linux hands the word to the next owner, who finds the marker if the state is lost.
#[verifier::external_body]
#[inline(always)]
fn hand_over(m: &Mutex, shared: bool, Tracked(l): Tracked<&mut Look>)
    requires
        about(*old(l), m), old(l).found().stage is Announced, shared == (m.kind & 128 != 0),
        left_word(old(l).found().old) != 0 ==> old(l).found().marked,
    ensures became(*old(l), *final(l), Found { stage: Stage::Given, ..old(l).found() }),
{
    let _ = kernel(m, false, shared, ptr::null());
}

/// The same as `unlock`. Linux has the queue, so if a thread waits, it hands the word on.
#[inline(always)]
pub(super) fn unlock_inheriting(m: &Mutex, Tracked(body): Tracked<&mut Body>) -> i32
    requires (m.kind & !140u32) <= 2, m.kind & 12 == 12, able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    release_listed(m, true, Tracked(body))
}
}
#[unsafe(no_mangle)]
/// # Safety
/// A live and initialized POSIX mutex. Success is possible only while owned
/// by the calling recovery thread; concurrent contenders can set the wait bit.
pub unsafe extern "C" fn pthread_mutex_consistent(p: *mut Mutex) -> i32 {
    let m = unsafe { &*p };
    let me = tid();
    let mut old = m.held.load(SeqCst);
    loop {
        let e = consistency(m.kind, old, me);
        if e != 0 {
            return e;
        }
        match m
            .held
            .compare_exchange_weak(old, consistent_word(old), SeqCst, SeqCst)
        {
            Ok(_) => return 0,
            Err(v) => old = v,
        }
    }
}
#[unsafe(no_mangle)]
/// Blocked signals, after TSD/cleanup handlers. The memory of a detached
/// caller must not be unmapped if Linux refuses to drop its registered head.
unsafe extern "C" fn __velc_robust_cleanup() -> i32 {
    let h = unsafe { &*head() };
    let root = (&h.next as *const AtomicUsize).expose_provenance();
    let some = h.next.load(SeqCst) != root;
    // SAFETY: once in this call from C.
    let (guest, body) = come(some, unsafe { seen::comer() });
    let e = give_up_all(h, root);
    go(guest, body);
    if e != 0 {
        return e;
    }
    if matches!(h.offset.load(SeqCst), 0 | REFUSED) {
        return 0;
    }
    let e = futex_error(raw(273, 0, size_of::<Head>(), 0, 0, 0, 0));
    if e == 0 {
        h.offset.store(0, SeqCst);
    }
    e
}
fn give_up_all(h: &Head, root: usize) -> i32 {
    loop {
        let n = h.next.load(SeqCst);
        if n == root {
            break;
        }
        let Some(base) = object_from_node(n) else {
            return 22;
        };
        let m = unsafe { &*ptr::with_exposed_provenance::<Mutex>(base) };
        h.pending.store(n, SeqCst);
        h.next.store(m.next.load(SeqCst), SeqCst);
        let shared = m.kind & 128 != 0;
        let waiting = m.waiters.load(SeqCst);
        let address = m.held.as_ptr().expose_provenance();
        let old = m.held.swap(DIED, SeqCst);
        h.pending.store(0, SeqCst);
        if exit_wakes(unlock_wakes(old), waiting) {
            wake_at(address, 1, shared);
        }
    }
    0
}
