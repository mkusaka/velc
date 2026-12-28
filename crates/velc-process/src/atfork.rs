//! Append-only, per-call snapshots. The immutable old edge is linked before publication;
//! the reverse edge is release-published under the short registry lock. No registry lock
//! is held during a user callback. Registrations live until process termination.
use core::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicPtr, AtomicUsize, Ordering},
};
use vstd::prelude::*;
type Handler = Option<unsafe extern "C" fn()>;
struct Entry {
    older: *mut Entry,
    newer: AtomicPtr<Entry>,
    id: usize,
    prepare: Handler,
    parent: Handler,
    child: Handler,
}
static GATE: Lock = Lock::new();
static FIRST: AtomicPtr<Entry> = AtomicPtr::new(ptr::null_mut());
static LAST: AtomicPtr<Entry> = AtomicPtr::new(ptr::null_mut());
static COUNT: AtomicUsize = AtomicUsize::new(0);
unsafe extern "C" {
    // Its own memory, as in musl: a malloc of the program may call this unit.
    #[link_name = "__velc_malloc"]
    fn malloc(z: usize) -> *mut c_void;
    #[link_name = "__velc_free"]
    fn free(p: *mut c_void);
}
core::arch::global_asm!(".hidden __velc_malloc, __velc_free");
#[derive(Clone, Copy)]
pub(super) struct Snapshot {
    first: *mut Entry,
    last: *mut Entry,
    n: usize,
}
verus! {
#[inline(always)]
fn register_count(n:usize)->(r:Option<usize>) ensures match r{Some(k)=>k as int==n as int+1,None=>n==usize::MAX},
{n.checked_add(1)}
#[inline(always)]
fn expected(n:usize,i:usize,prepare:bool)->(id:Option<usize>)
 ensures match id{Some(k)=>i<n && k<n && (if prepare {k as int+i as int+1==n as int}else{k==i}),None=>i>=n},
{if i>=n{None}else if prepare{proof{inverse_positions(n,i);}Some(n-1-i)}else{Some(i)}}
#[inline(always)]
fn step(n:usize,i:usize)->(r:Option<usize>)
 ensures match r{Some(next)=>next as int==i as int+1 && next<=n,None=>i>=n},
{if i<n{Some(i+1)}else{None}}
#[inline(always)]
fn selector(phase:i32)->(kind:u8)
 ensures (phase<0 ==> kind==0) && (phase==0 ==> kind==1) && (phase>0 ==> kind==2),
{if phase<0{0}else if phase==0{1}else{2}}
// Checked finite order on the actual dispatch indices, independently of raw pointer provenance.
proof fn inverse_positions(n:usize,i:usize)
 requires i<n,
 ensures (n as int-1-i as int)+i as int==n as int-1,
         0<=((n as int)-1-(i as int))<n as int,
{}
}
pub(super) fn close() {
    GATE.close();
}
/// # Safety
/// The thread called `close` before, or it is the copy of one that did.
pub(super) unsafe fn reopen() {
    unsafe { GATE.reopen() }
}
pub(super) fn snapshot() -> Snapshot {
    let _guard = GATE.guard();
    Snapshot {
        first: FIRST.load(Ordering::Relaxed),
        last: LAST.load(Ordering::Relaxed),
        n: COUNT.load(Ordering::Relaxed),
    }
}
pub(super) fn run(s: Snapshot, phase: i32) {
    let how = selector(phase);
    let backwards = how == 0;
    let mut pos = if backwards { s.last } else { s.first };
    let mut i = 0usize;
    while let Some(expect) = expected(s.n, i, backwards) {
        if pos.is_null() {
            return;
        }
        let p = unsafe { &*pos };
        if p.id != expect {
            return;
        }
        let func = match how {
            0 => p.prepare,
            1 => p.parent,
            _ => p.child,
        };
        if let Some(f) = func {
            unsafe { f() }
        }
        let Some(j) = step(s.n, i) else { return };
        i = j;
        if i < s.n {
            pos = if backwards {
                p.older
            } else {
                p.newer.load(Ordering::Acquire)
            }
        }
    }
}
/// # Safety
/// Any non-null callback must remain callable for future fork calls.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_atfork(pre: Handler, par: Handler, child: Handler) -> i32 {
    unsafe {
        let p = malloc(size_of::<Entry>()).cast::<Entry>();
        if p.is_null() {
            return 12;
        }
        let guard = GATE.guard();
        let old = COUNT.load(Ordering::Relaxed);
        let prior = LAST.load(Ordering::Relaxed);
        let Some(n) = register_count(old) else {
            drop(guard);
            free(p.cast());
            return 12;
        };
        p.write(Entry {
            older: prior,
            newer: AtomicPtr::new(ptr::null_mut()),
            id: old,
            prepare: pre,
            parent: par,
            child,
        });
        if prior.is_null() {
            FIRST.store(p, Ordering::Relaxed)
        } else {
            (*prior).newer.store(p, Ordering::Release)
        }
        LAST.store(p, Ordering::Relaxed);
        COUNT.store(n, Ordering::Relaxed);
        drop(guard);
        0
    }
}

#[path = "../../velc-lock/src/sleeping.rs"]
mod sleeping;
use sleeping::Lock;
