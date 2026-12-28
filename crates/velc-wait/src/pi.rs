//! Non-robust priority-inheriting Linux mutexes: use the native PI kernel
//! queue for contested locks, never an ordinary FUTEX_WAIT/WAKE on the PI
//! word. Uncontested handoff uses the same owner word as the kernel and musl.
use super::{
    Mutex, Timespec, futex_error, mutex_type,
    normal::forget,
    owned,
    owner::{self, Look},
    raw, recurse_release, recurse_update,
    seen::Body,
    tid, timespec_error, wait_retry, wait_word,
};
#[cfg(verus_keep_ghost)]
use super::{
    owner::{Found, Stage, became, owns},
    seen::able,
};
use core::{
    ptr,
    sync::atomic::{
        AtomicU32,
        Ordering::{Acquire, Relaxed, Release},
        fence,
    },
};
use vstd::prelude::*;
verus! {
#[inline(always)]
fn command(take:bool,shared:bool)->(r:usize)
 ensures (r&127usize)==if take {6usize}else{7usize}, ((r&128usize)==0)==shared,
         r==if shared {if take{6usize}else{7usize}}else if take{134usize}else{135usize}
{
 assert((6usize&127usize)==6usize && (7usize&127usize)==7usize && (134usize&127usize)==6usize && (135usize&127usize)==7usize
    && (6usize&128usize)==0usize && (7usize&128usize)==0usize && (134usize&128usize)==128usize && (135usize&128usize)==128usize) by(bit_vector);
 if shared{if take{6}else{7}}else if take{134}else{135}
}
#[inline(always)]
fn lock_result(e:i32,kind:u32)->(r:u8)
 requires kind<=2
 ensures (r==0)==(e==0),(r==1)==(e==4),(r==2)==(e==3 || (e==35 && kind!=2)),r<=3
{if e==0{0}else if e==4{1}else if e==3 || (e==35 && kind!=2){2}else{3}}
#[inline(always)]
fn abandoned(v:u32,marker:u32)->(r:bool)
 ensures r==((v&0x40000000u32)!=0 || marker!=0)
{v&0x40000000!=0 || marker!=0}
#[inline(always)]
fn self_action(kind:u32,immediate:bool)->(r:u8)
 requires kind<=2
 ensures (r==0)==(kind==1),(r==1)==(kind!=1 && immediate),(r==2)==(kind==2 && !immediate),r<=3
{if kind==1{0}else if immediate{1}else if kind==2{2}else{3}}
}
#[inline(always)]
pub(super) fn kernel(m: &Mutex, take: bool, shared: bool, ts: *const Timespec) -> i32 {
    futex_error(raw(
        202,
        m.held.as_ptr().expose_provenance(),
        command(take, shared),
        0,
        ts as usize,
        0,
        0,
    ))
}
// No live owner remains, or the normal (non-error-checking) owner attempts
// to relock itself. An unrelated futex, local to this thread, cannot wake
// another program's waiter or alter kernel ownership of the PI word.
#[inline(always)]
pub(super) fn wait_deadline(ts: *const Timespec) -> i32 {
    let never = AtomicU32::new(0);
    loop {
        let e = wait_word(&never, 0, ts, 0, false);
        if !wait_retry(e) {
            return e;
        }
    }
}
#[inline(always)]
pub(super) fn lock(m: &Mutex, immediate: bool, ts: *const Timespec) -> i32 {
    let (kind, shared) = mutex_type(m.kind);
    let me = tid();
    if me == 0 || me >= 0x3fffffff {
        return 11;
    }
    let mut old = m.held.load(Relaxed);
    if m.waiters.load(Acquire) == 0 && old == 0 {
        match m.held.compare_exchange(0, me, Acquire, Relaxed) {
            Ok(_) => {
                m.recurse.store(0, Relaxed);
                return 0;
            }
            Err(v) => old = v,
        }
    }
    if owned(old, me) {
        match self_action(kind, immediate) {
            0 => {
                let Some(n) = recurse_update(m.recurse.load(Relaxed)) else {
                    return 11;
                };
                m.recurse.store(n, Relaxed);
                return 0;
            }
            1 => return 16,
            2 => return 35,
            _ => return wait_deadline(ts),
        }
    }
    if immediate {
        return 16;
    }
    if !ts.is_null() {
        let t = unsafe { &*ts };
        let e = timespec_error(t.sec, t.ns);
        if e != 0 {
            return e;
        }
    }
    if m.waiters.load(Acquire) != 0 {
        return wait_deadline(ts);
    }
    loop {
        let e = kernel(m, true, shared, ts);
        match lock_result(e, kind) {
            0 => {
                fence(Acquire);
                if abandoned(m.held.load(Relaxed), m.waiters.load(Relaxed)) {
                    m.waiters.store(u32::MAX, Release);
                    let k = kernel(m, false, shared, ptr::null());
                    if k != 0 {
                        return k;
                    }
                    return wait_deadline(ts);
                }
                m.recurse.store(0, Relaxed);
                return 0;
            }
            1 => continue,
            2 => return wait_deadline(ts),
            _ => return e,
        }
    }
}
verus! {
/// Linux hands the word to the next owner, or frees it. The word names this thread, so
/// it is the owner for Linux too.
#[verifier::external_body]
#[inline(always)]
fn hand_over(m: &Mutex, shared: bool, Tracked(l): Tracked<&mut Look>) -> i32
    requires owns(*old(l), m), old(l).found().stage is Out, shared == (m.kind & 128 != 0),
    ensures became(*old(l), *final(l), Found { stage: Stage::Given, ..old(l).found() }),
{
    fence(Release);
    kernel(m, false, shared, ptr::null())
}

/// Only the owner gives the mutex back, once it has given back each lock of a recursive
/// one. If no thread waits, that needs no system call.
#[inline(always)]
pub(super) fn unlock(m: &Mutex, Tracked(body): Tracked<&mut Body>) -> i32
    requires (m.kind & !140u32) <= 2, m.kind & 12 == 8, able(*old(body)),
    ensures able(*final(body)), final(body).eyes == old(body).eyes,
{
    let (kind, shared) = mutex_type(m.kind);
    let (old, Tracked(l)) = owner::look(m, Relaxed, Tracked(body.hand.tracked_take()));
    let tracked mut l = l;
    let me = owner::me(Tracked(&l));
    if !owned(old, me) {
        proof { body.hand = Some(l.rest(m)); }
        return 1;
    }
    let depth = if kind == 1 { owner::depth(m, Relaxed, Tracked(&mut l)) } else { 0 };
    if let Some(n) = recurse_release(depth) {
        owner::keep(m, n, Relaxed, Tracked(&mut l));
        proof { body.hand = Some(l.rest(m)); }
        return 0;
    }
    let ghost flags = m.kind;
    assert(flags & 12 == 8 ==> flags & 4 == 0) by (bit_vector);
    forget(m, Tracked(&mut l));
    let r = if owner::leave_plain(m, me, Tracked(&mut l)) { 0 } else { hand_over(m, shared, Tracked(&mut l)) };
    proof { body.hand = Some(l.rest(m)); }
    r
}
}
