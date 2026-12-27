//! Native x86-64 robust-lock ownership. Link nodes are embedded in the mutex;
//! only the owning thread mutates its list, and every in-flight transfer is
//! published to Linux before changing the owner. Lifetime/atomic/futex and
//! kernel death processing are ABI boundaries, not a proof of their effects.
use super::{
    Mutex, Timespec, exit_wakes, futex_error, mark_and_wait, mutex_type, owned,
    pi::{kernel, wait_deadline},
    raw, recurse_release, recurse_update, tid, timespec_error, unlock_wakes, vm, wait_retry,
    wake_at,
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
#[repr(C)]
struct Head {
    next: AtomicUsize,
    offset: AtomicIsize,
    pending: AtomicUsize,
}
const _: () = assert!(
    size_of::<Head>() == 24
        && align_of::<Head>() == 8
        && offset_of!(Mutex, next) == 32
        && offset_of!(Mutex, prev) == 24
        && offset_of!(Mutex, held) == 4
);
const DIED: u32 = 0x40000000;
const INVALID: u32 = 0x7fffffff;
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
/// A recursive or error-checking mutex that is not robust gets into the list too.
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
#[inline(always)]
pub(super) fn unlock(m: &Mutex) -> i32 {
    let (kind, shared) = mutex_type(m.kind);
    let old = m.held.load(SeqCst);
    if !owned(old, tid()) {
        return 1;
    }
    if kind == 1
        && let Some(n) = recurse_release(m.recurse.load(SeqCst))
    {
        m.recurse.store(n, SeqCst);
        return 0;
    }
    let h = unsafe { &*head() };
    // The kernel looks at the pending mutex if the process ends now. The next
    // owner can unmap it at once.
    let guest = shared.then(|| vm::enter(Tracked::assume_new()));
    let target = m.held.as_ptr().expose_provenance();
    h.pending
        .store((&m.next as *const AtomicUsize).expose_provenance(), SeqCst);
    unlink(h, m);
    let waiting = m.waiters.load(SeqCst);
    let new = release_word(old);
    let was = m.held.swap(new, SeqCst);
    h.pending.store(0, SeqCst);
    if exit_wakes(unlock_wakes(was), waiting) {
        wake_at(
            target,
            if new == INVALID { i32::MAX as u32 } else { 1 },
            shared,
        );
    }
    if let Some(guest) = guest {
        vm::leave(guest);
    }
    0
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
pub(super) fn unlock_inheriting(m: &Mutex) -> i32 {
    let (kind, shared) = mutex_type(m.kind);
    let old = m.held.load(SeqCst);
    if !owned(old, tid()) {
        return 1;
    }
    if kind == 1
        && let Some(n) = recurse_release(m.recurse.load(SeqCst))
    {
        m.recurse.store(n, SeqCst);
        return 0;
    }
    let h = unsafe { &*head() };
    let guest = shared.then(|| vm::enter(Tracked::assume_new()));
    h.pending
        .store((&m.next as *const AtomicUsize).expose_provenance(), SeqCst);
    unlink(h, m);
    let new = release_word(old);
    if unlock_wakes(old) || m.held.compare_exchange(old, new, SeqCst, SeqCst).is_err() {
        if new != 0 {
            m.waiters.store(u32::MAX, SeqCst);
        }
        let _ = kernel(m, false, shared, ptr::null());
    }
    h.pending.store(0, SeqCst);
    if let Some(guest) = guest {
        vm::leave(guest);
    }
    0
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
    let guest = some.then(|| vm::enter(Tracked::assume_new()));
    let e = give_up_all(h, root);
    if let Some(guest) = guest {
        vm::leave(guest);
    }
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
