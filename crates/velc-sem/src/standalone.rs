#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    mem::{MaybeUninit, align_of, offset_of, size_of},
    ptr,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};
use errno::set_errno;
use vstd::{
    atomic::{PAtomicU32, PermissionU32},
    invariant::open_atomic_invariant,
    prelude::*,
};

#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[cfg(verus_keep_ghost)]
#[path = "../../velc-lock/src/futex.rs"]
mod futex;
#[cfg(verus_keep_ghost)]
#[path = "../../velc-lock/src/ledger.rs"]
mod ledger;
#[cfg(verus_keep_ghost)]
mod shared;
#[cfg(verus_keep_ghost)]
mod steps;
/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
mod shared {
    pub struct Shared;
    pub struct Me;
    pub struct Call;
    pub struct Queue;
    pub struct Names;
    pub struct Past;
}
#[cfg(not(verus_keep_ghost))]
use shared::{Call, Me, Names, Past, Queue, Shared};
#[cfg(verus_keep_ghost)]
use {
    futex::*,
    ledger::*,
    shared::*,
    steps::*,
    vstd::{invariant::OpenInvariantCredit, open_atomic_invariant_in_proof},
};

verus! {
#[repr(C)]
pub struct Sem {
    value: PAtomicU32,
    waiters: PAtomicU32,
    flag: u32,
    rest: [MaybeUninit<u32>; 5],
}
#[repr(C)]
pub struct Timespec {
    sec: i64,
    ns: i64,
}
}
const _: () = assert!(
    size_of::<Sem>() == 32
        && align_of::<Sem>() == 4
        && offset_of!(Sem, waiters) == 4
        && offset_of!(Sem, flag) == 8
        && size_of::<Timespec>() == 16
);

unsafe extern "C" {
    fn pthread_testcancel();
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
    /// Whether a handler without SA_RESTART was ever installed.
    static __velc_interrupts: AtomicU32;
}
core::arch::global_asm!(".hidden __velc_interrupts");

verus! {
#[inline(always)]
fn initial(value:u32,shared:i32)->(r:Option<(u32,u32)>)
 ensures
 r.is_none()==(value>0x7fffffff),
 r.is_some() ==> (r.unwrap().0==value && r.unwrap().1==if shared==0 {128u32}else{0u32})
{if value>0x7fffffff {None}else{Some((value,if shared==0 {128}else{0}))}}

#[inline(always)]
fn count(v:u32)->(r:u32)
 ensures r<=0x7fffffff, r==v%0x80000000, r==v&0x7fffffff
{
 let r=v&0x7fffffff;
 assert(v&0x7fffffff==v%0x80000000) by(bit_vector);
 r
}

#[inline(always)]
fn take(v:u32)->(r:Option<u32>)
 ensures r.is_none()==(v&0x7fffffff==0),
 r.is_some() ==> (r.unwrap() as int+1==v as int
 && r.unwrap()&0x80000000==v&0x80000000
 && (r.unwrap()&0x7fffffff) as int+1==(v&0x7fffffff) as int)
{
 if count(v)==0 {None}else {
     let next=v-1;
     assert(next&0x80000000==v&0x80000000) by(bit_vector) requires next as int+1==v as int, v&0x7fffffff!=0;
     assert(next&0x7fffffff==(v&0x7fffffff)-1) by(bit_vector) requires next as int+1==v as int, v&0x7fffffff!=0;
     Some(next)
 }
}

#[inline(always)]
fn publish(v:u32,waiters:u32)->(r:Option<(u32,u32)>)
 ensures r.is_none()==(v&0x7fffffff==0x7fffffff),
   r.is_some() ==> ((r.unwrap().0&0x7fffffff) as int==(v&0x7fffffff) as int+1
    && r.unwrap().0&0x80000000==if waiters<=1 {0u32}else{v&0x80000000}
    && r.unwrap().1==if waiters>1 {1u32}else if waiters!=0 || v>=0x80000000 {0x7fffffffu32}else{0u32})
{
 if count(v)==0x7fffffff {return None;}
 assert(v<0xffffffff) by(bit_vector) requires v&0x7fffffff!=0x7fffffff;
 let incremented=v+1;
 assert((incremented&0x7fffffff)==(v&0x7fffffff)+1) by(bit_vector)
   requires incremented==v+1, v&0x7fffffff!=0x7fffffff;
 assert(incremented&0x80000000==v&0x80000000) by(bit_vector)
   requires incremented==v+1, v&0x7fffffff!=0x7fffffff;
 let new=if waiters<=1 {count(incremented)}else{incremented};
 assert(new&0x7fffffff==incremented&0x7fffffff) by(bit_vector) requires new==incremented || new==incremented&0x7fffffff;
 if waiters<=1 {assert(new&0x80000000==0) by(bit_vector) requires new==incremented&0x7fffffff;}
 let wake=if waiters>1 {1}else if waiters!=0 || v>=0x80000000 {0x7fffffff}else{0};
 Some((new,wake))
}

#[inline(always)]
fn park_marker()->(r:u32)
 ensures r==0x80000000u32
{0x80000000}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn deadline_error(sec:i64,ns:i64)->(r:i32)
 ensures r==if ns<0 || ns>=1000000000 {22i32}else if sec<0{110i32}else{0i32}
{if ns<0 || ns>=1000000000 {22}else if sec<0 {110}else{0}}

#[inline(always)]
fn wait_op(timed:bool,flag:u32)->(r:usize)
 requires flag==0 || flag==128
 ensures r as int==flag as int+ if timed {265int}else{0int}
{flag as usize + if timed {265}else{0}}

#[inline(always)]
fn error(raw:usize)->(r:i32)
 ensures if raw>=usize::MAX-4094 {1<=r<=4095 && raw as int+r as int==usize::MAX as int+1}else{r==0}
{if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32}else{0}}

#[inline(always)]
fn retry(e:i32)->(r:bool)
 ensures r==(e==0 || e==11)
{e==0 || e==11}
}

/// A wakeup on this target. The result is an error or 0.
fn futex(p: *mut u32, op: usize, value: u32) -> i32 {
    let out;
    // SAFETY: a wakeup. The kernel uses the address as a name and reads no
    // memory through it; there is no deadline and no second word.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")202usize=>out,in("rdi")p,in("rsi")op,
        in("rdx")value as usize,in("r10")0usize,in("r8")0usize,in("r9")u32::MAX as usize,
        lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(202usize),
                crate::arch::Word::word(p),
                crate::arch::Word::word(op),
                crate::arch::Word::word(value as usize),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(u32::MAX as usize),
            ) as _;
        }
    }
    error(out)
}
/// The call behind `kernel_wait`. The kernel ends a wait with a deadline also
/// after a handler with SA_RESTART. As in musl such an end looks like a word that
/// changed, so the wait goes on, until the first handler without that flag.
#[inline(always)]
fn futex_wait<T>(at: *mut u32, op: usize, value: u32, time: *const T) -> i32 {
    // SAFETY: the word belongs to a live semaphore, and the deadline is null or
    // one that the caller lets us read. The kernel writes no memory.
    let e = error(unsafe {
        __velc_syscall_cp(
            202,
            at.expose_provenance(),
            op,
            value as usize,
            time.expose_provenance(),
            0,
            u32::MAX as usize,
        )
    });
    // SAFETY: a static of the signal unit.
    if e == 4 && unsafe { &__velc_interrupts }.load(Relaxed) == 0 {
        11
    } else {
        e
    }
}
/// `kernel_wait` below for the ordinary compiler: the macro cannot erase the
/// contract of a function with `atomically`, only a call of it. Both objects
/// must be equal, so this cannot do anything else than the verified one.
#[cfg(not(verus_keep_ghost))]
#[inline(always)]
fn kernel_wait(
    at: *mut u32,
    op: usize,
    value: u32,
    time: *const Timespec,
    _step: Tracked<()>,
) -> i32 {
    futex_wait(at, op, value, time)
}
#[cfg(verus_keep_ghost)]
verus! {
/// FUTEX_WAIT, as a cancellation point. The kernel changes its line of
/// sleeping threads in steps: it compares the word and adds the thread in one step,
/// if it does so at all, and a signal may take the thread out and let the same call
/// begin again (`Err`, any number of times). At the end (`Ok`) it takes the thread out. A call that returns an error did not use up a wakeup. It is generic so
/// that no erased part of its contract gets into the object.
#[verifier::external_body]
#[inline(always)]
fn kernel_wait<T>(at: *mut u32, op: usize, value: u32, time: *const T) -> (r: i32)
    atomically (step) {
        (now: (PermissionU32, Queue)) -> (next: Result<
            (PermissionU32, Queue, Ghost<End>), (PermissionU32, Queue, OpenInvariantCredit)>),
        requires
            at == address(now.0@.patomic), now.1@.at == now.0@.patomic,
            reaches(op, if time@.addr != 0 { 265 } else { 0 }, now.1@.flag), value != 0,
        ensures
            match next {
                Err((p, q, _)) => p == now.0 && (leaves(now.1@, q@)
                    || p@.value == value && q@ == (Line { asleep: now.1@.asleep + 1, ..now.1@ })),
                Ok((p, q, end)) => p == now.0 && ended(now.1@, q@, end@),
            },
        outer_mask any,
        inner_mask none,
    },
    ensures
        next matches Ok((_, _, end)) && (end@ is Woken ==> r == 0),
        0 <= r <= 4095,
        r == 38 ==> !has_private() && op >= 128 && op != 265,
{
    futex_wait(at, op, value, time)
}
}
verus! {
/// The word of a semaphore as the kernel sees it.
#[inline(always)]
pub uninterp spec fn address(value: int) -> *mut u32;

/// `inv` holds the ghost state of this semaphore.
spec fn of(s: &Sem, inv: &Shared) -> bool {
    &&& inv.constant().value == s.value.id()
    &&& inv.constant().waiters == s.waiters.id()
    &&& inv.constant().flag == s.flag
    &&& s.flag == 0 || s.flag == 128
}

/// A futex operation that reaches the threads at a word with this flag.
#[inline(always)]
pub open spec fn reaches(op: usize, plain: int, flag: u32) -> bool {
    op == plain + flag || (op == plain && !has_private())
}

/// The promise of the C caller: `p` is a live semaphore that `sem_init` made
/// and that only these functions change.
#[verifier::external_body]
#[inline(always)]
unsafe fn live<'a>(p: *mut Sem) -> (r: (&'a Sem, Tracked<&'a Shared>))
    ensures of(r.0, r.1@),
{
    // SAFETY: the same promise.
    (unsafe { &*p }, Tracked::assume_new())
}

/// This call from C, for the proofs.
///
/// # Safety
/// It runs once in a call from C.
#[verifier::external_body]
#[inline(always)]
unsafe fn caller() -> (r: Tracked<Call>)
    ensures named(r@.number()),
{
    Tracked::assume_new()
}

/// A futex word in memory that nobody uses yet, so nobody sleeps there.
#[verifier::external_body]
#[inline(always)]
fn fresh(v: u32, _flag: u32) -> (r: (PAtomicU32, Tracked<PermissionU32>, Tracked<Queue>))
    ensures
        r.1@@.patomic == r.0.id(), r.1@@.value == v,
        r.2@@ == (Line { at: r.0.id(), flag: _flag, asleep: 0, woken: 0 }),
{
    let (a, p) = PAtomicU32::new(v);
    (a, p, Tracked::assume_new())
}

/// Hands a new semaphore to the C caller; `live` takes it back.
#[verifier::external_body]
#[inline(always)]
unsafe fn place(p: *mut Sem, value: PAtomicU32, waiters: PAtomicU32, flag: u32, _inv: Tracked<Shared>)
    requires
        _inv@.constant().value == value.id(), _inv@.constant().waiters == waiters.id(),
        _inv@.constant().flag == flag, flag == 0 || flag == 128,
{
    // SAFETY: the caller of `sem_init` gave writable storage that nobody uses.
    // The rest of it stays as it was, like with musl.
    unsafe {
        (&raw mut (*p).value).write(value);
        (&raw mut (*p).waiters).write(waiters);
        (&raw mut (*p).flag).write(flag);
    }
}

/// Stores one result for the C caller.
#[verifier::external_body]
#[inline(always)]
unsafe fn store(out: *mut i32, value: i32) {
    // SAFETY: the caller of `sem_getvalue` gave a writable int.
    unsafe { out.write(value) }
}

/// Sets `errno`.
fn fail(e: i32) -> (r: i32)
    requires e > 0,
    ensures r == -1,
{
    set_errno(e);
    -1
}

#[verifier::external_body]
#[inline(always)]
fn word(s: &Sem) -> (r: *mut u32)
    ensures r == address(s.value.id()),
{
    ptr::from_ref(&s.value).cast::<u32>().cast_mut()
}

/// FUTEX_WAKE. The kernel uses the address only: the semaphore may be gone
/// already. There are never more threads than `n` can count.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
fn kernel_wake(at: *mut u32, op: usize, n: u32, Tracked(line): Tracked<&mut Queue>) -> (r: i32)
    requires
        at == address(old(line)@.at), reaches(op, 1, old(line)@.flag),
        n == 1 || n == 0x7fffffff,
    ensures
        r == 38 ==> !has_private() && op != 1 && final(line)@ == old(line)@,
        r != 38 ==> woke(old(line)@, final(line)@, n) && old(line)@.asleep <= 0x7fffffff,
    opens_invariants none
    no_unwind
{
    futex(at, op, n)
}

/// Sets what a request to cancel this thread does: 0 lets it end the thread, 1
/// keeps it for later, and 2 makes it an error of the waits. Gives what was set.
#[verifier::external_body]
#[inline(always)]
fn cancel_state(state: i32) -> i32
    requires 0 <= state <= 2,
{
    let mut old = 0;
    // SAFETY: the calling thread's own mode and a live output.
    unsafe { pthread_setcancelstate(state, &raw mut old) };
    old
}

/// The thread may end here, so it must not owe anything.
#[verifier::external_body]
#[inline(always)]
fn cancellation_point(_k: Ghost<Names>, _me: Tracked<&Me>)
    requires _me@.owes(_k@, free()), named(_me@.id()),
{
    // SAFETY: the call has no conditions.
    unsafe { pthread_testcancel() }
}

/// Makes a cancellation that arrives during the wait an error, so that the
/// thread can leave the count of waiters first. Says whether the thread allowed
/// requests before. If it did not, that stays so.
#[inline(always)]
fn hold_cancellation() -> bool {
    let mode = cancel_state(2);
    if mode == 1 || mode == 2 {
        let _ = cancel_state(mode);
    }
    mode == 0
}

/// Allows requests again if they were, and makes up for one that ended the wait.
#[inline(always)]
fn allow_cancellation(allowed: bool, e: i32, Ghost(k): Ghost<Names>, Tracked(me): Tracked<&Me>)
    requires e != 0 ==> me.owes(k, free()), named(me.id()),
{
    if allowed {
        let _ = cancel_state(0);
        if e == 125 {
            cancellation_point(Ghost(k), Tracked(me));
        }
    }
}

/// The deadline of the C caller.
#[verifier::external_body]
#[inline(always)]
fn deadline<'a>(time: *const Timespec) -> &'a Timespec
    requires time@.addr != 0,
{
    // SAFETY: the caller gave a readable deadline, which stays as it is.
    unsafe { &*time }
}

/// The error of a deadline that no wait can use.
#[inline(always)]
fn malformed(time: *const Timespec) -> (r: i32)
    ensures r == 0 || r == 22 || r == 110, time@.addr == 0 ==> r == 0,
{
    if time.addr() == 0 {
        0
    } else {
        let t = deadline(time);
        deadline_error(t.sec, t.ns)
    }
}

#[verifier::external_body]
#[inline(always)]
fn pause() {
    #[cfg(target_arch = "aarch64")]
    arch::pause();
    #[cfg(not(target_arch = "aarch64"))]
    core::hint::spin_loop();
}

/// The semaphore of `sem_init` with its ghost state.
#[inline(always)]
fn make(value: u32, flag: u32) -> (r: (PAtomicU32, PAtomicU32, Tracked<Shared>))
    requires value <= 0x7fffffff,
    ensures
        r.2@.constant().value == r.0.id(), r.2@.constant().waiters == r.1.id(),
        r.2@.constant().flag == flag, r.2@.constant().initial == value,
{
    let (a, Tracked(p), Tracked(line)) = fresh(value, flag);
    let (b, Tracked(q)) = PAtomicU32::new(0);
    (a, b, Tracked(open_shop(p, q, line)))
}

/// One futex wait, each of whose steps is one of `steps.rs`.
#[inline(always)]
#[verifier::loop_isolation(false)]
fn wait_once(s: &Sem, op: usize, time: *const Timespec, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>)
    -> (r: (i32, Tracked<Me>))
    requires
        of(s, inv), me.owes(inv.constant(), listed()),
        reaches(op, if time@.addr != 0 { 265 } else { 0 }, s.flag),
    ensures
        r.1@.id() == me.id(), listed_duty(r.1@, inv.constant()),
        r.0 != 0 ==> r.1@.owes(inv.constant(), listed()),
        r.0 == 38 ==> !has_private(), r.0 >= 0,
{
    let at = word(s);
    let marker = park_marker();
    let ghost id = me.id();
    // An option, and no name for the constant: the verifier fails on others.
    let tracked mut mine = Some(me);
    let tracked mut credit = vstd::invariant::create_open_invariant_credit();
    let e = kernel_wait(at, op, marker, time) atomically loop |update|
        invariant mine is Some, mine->0.owes(inv.constant(), listed()), mine->0.id() == id,
    {
        let tracked mut more = None;
        open_atomic_invariant!(credit => inv => c => {
            let ghost before = c;
            let tracked next = update((c.value, c.queue));
            match next {
                Ok((value, queue, end)) => {
                    c.value = value;
                    c.queue = queue;
                    let tracked m = mine.tracked_take();
                    mine = Some(on_return(&mut c, m, inv.constant(), before, end@));
                }
                Err((value, queue, another)) => {
                    c.value = value;
                    c.queue = queue;
                    if leaves(before.queue@, c.queue@) {
                        let tracked m = mine.tracked_take();
                        mine = Some(on_return(&mut c, m, inv.constant(), before, End::Left));
                    } else {
                        on_sleep(&mut c, inv.constant(), before);
                    }
                    more = Some(another);
                }
            }
        });
        match more {
            None => break,
            Some(another) => credit = another,
        }
    };
    (e, Tracked(mine.tracked_unwrap()))
}

/// Sleeps while the word is the marker, and leaves the count of waiters. A
/// thread that left the queue by itself gets an error. After 0 it may have
/// been woken.
#[inline(always)]
fn park(s: &Sem, time: *const Timespec, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>)
    -> (r: (i32, Tracked<Me>))
    requires of(s, inv), me.owes(inv.constant(), listed()), named(me.id()),
    ensures
        r.1@.id() == me.id(), duty(r.1@, inv.constant()),
        r.0 != 0 ==> r.1@.owes(inv.constant(), free()), r.0 >= 0,
{
    let allowed = hold_cancellation();
    let op = wait_op(time.addr() != 0, s.flag);
    let (mut e, Tracked(mut me)) = wait_once(s, op, time, Tracked(inv), Tracked(me));
    if e == 38 && op & 128 != 0 {
        proof { without_flag(op); }
        let (again, Tracked(after)) = wait_once(s, op & !128, time, Tracked(inv), Tracked(me));
        e = again;
        proof { me = after; }
    }
    let Tracked(me) = leave(s, Tracked(inv), Tracked(me));
    allow_cancellation(allowed, e, Ghost(inv.constant()), Tracked(&me));
    (e, Tracked(me))
}

proof fn without_flag(op: usize)
    ensures
        op == 128 || op == 393 || op == 129 ==> op & !128 == op - 128,
        op == 0 || op == 265 || op == 1 ==> op & 128 == 0,
{
    assert((op == 128 || op == 393 || op == 129 ==> op & !128 == op - 128)
        && (op == 0 || op == 265 || op == 1 ==> op & 128 == 0)) by (bit_vector);
}

/// Does the wakeup that a post owes.
#[inline(always)]
fn wake(at: *mut u32, flag: u32, n: u32, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>)
    -> (r: Tracked<Me>)
    requires
        at == address(inv.constant().value), flag == inv.constant().flag, flag == 0 || flag == 128,
        n == 1 || n == 0x7fffffff, me.owes(inv.constant(), owed(n)),
    ensures r@.id() == me.id(), r@.owes(inv.constant(), posted()),
{
    let op = flag as usize | 1;
    assert((flag == 0 ==> flag as usize | 1 == 1) && (flag == 128 ==> flag as usize | 1 == 129)) by (bit_vector);
    let tracked mut me = me;
    let e;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        e = kernel_wake(at, op, n, Tracked(&mut c.queue));
        proof {
            if e != 38 {
                me = on_wake(&mut c, me, inv.constant(), before, n);
            }
        }
    });
    if e == 38 && op & 128 != 0 {
        proof { without_flag(op); }
        let _e;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            _e = kernel_wake(at, op & !128, n, Tracked(&mut c.queue));
            proof { me = on_wake(&mut c, me, inv.constant(), before, n); }
        });
    }
    proof { without_flag(op); assert(129usize & 128 != 0) by (bit_vector); }
    Tracked(me)
}

/// A value that the semaphore had during the call.
#[inline(always)]
fn read(s: &Sem, Tracked(inv): Tracked<&Shared>) -> (r: (u32, Tracked<Past>))
    requires of(s, inv),
    ensures had(inv.constant(), r.1@, r.0),
{
    let v;
    let tracked past;
    open_atomic_invariant!(inv => c => {
        v = s.value.load(Tracked(&c.value));
        proof { past = look(&c, inv.constant()); }
    });
    (v, Tracked(past))
}

#[inline(always)]
fn read_waiters(s: &Sem, Tracked(inv): Tracked<&Shared>) -> u32
    requires of(s, inv),
{
    let w;
    open_atomic_invariant!(inv => c => { w = s.waiters.load(Tracked(&c.waiters)); });
    w
}

/// Takes one token, or finds that there is none.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn try_take(s: &Sem, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>) -> (r: (bool, Tracked<Me>))
    requires of(s, inv), duty(me, inv.constant()),
    ensures r.1@.id() == me.id(), r.1@.owes(inv.constant(), if r.0 { took() } else { free() }),
{
    let tracked mut mine = me;
    loop
        invariant of(s, inv), duty(mine, inv.constant()), mine.id() == me.id(),
    {
        let v;
        open_atomic_invariant!(inv => c => {
            v = s.value.load(Tracked(&c.value));
            proof {
                if tokens(v) == 0 {
                    mine = on_miss(&mut c, mine, inv.constant());
                }
            }
        });
        let Some(next) = take(v) else {
            return (false, Tracked(mine));
        };
        let done;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            done = s.value.compare_exchange_weak(Tracked(&mut c.value), v, next);
            proof {
                if done is Ok {
                    mine = on_take(&mut c, mine, inv.constant(), before);
                }
            }
        });
        if done.is_ok() {
            return (true, Tracked(mine));
        }
    }
}

/// Adds one token and wakes whom the new state needs awake. False: no room.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn post(s: &Sem, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>)
    -> (r: (bool, Tracked<Me>, Tracked<Past>))
    requires of(s, inv), me.owes(inv.constant(), free()),
    ensures
        r.1@.id() == me.id(), r.1@.owes(inv.constant(), if r.0 { posted() } else { free() }),
        !r.0 ==> had(inv.constant(), r.2@, r.2@.room().v) && tokens(r.2@.room().v) == 0x7fffffff,
{
    // Capture mode and raw address before publishing the token.
    let flag = s.flag;
    let at = word(s);
    let tracked mut mine = me;
    loop
        invariant
            of(s, inv), at == address(inv.constant().value), flag == s.flag,
            mine.owes(inv.constant(), free()), mine.id() == me.id(),
    {
        let (v, Tracked(past)) = read(s, Tracked(inv));
        let w = read_waiters(s, Tracked(inv));
        let Some((next, n)) = publish(v, w) else {
            return (false, Tracked(mine), Tracked(past));
        };
        proof { marked(v); marked(next); }
        let done;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            done = s.value.compare_exchange_weak(Tracked(&mut c.value), v, next);
            proof {
                if done is Ok {
                    mine = on_post(&mut c, mine, inv.constant(), before, n);
                }
            }
        });
        if done.is_ok() {
            if n != 0 {
                let Tracked(rest) = wake(at, flag, n, Tracked(inv), Tracked(mine));
                proof { mine = rest; }
            }
            return (true, Tracked(mine), Tracked(past));
        }
    }
}

proof fn marked(v: u32)
    ensures (v & 0x80000000 == 0x80000000) == (v >= 0x80000000), v & 0x80000000 == 0 || v & 0x80000000 == 0x80000000,
{
    assert((v & 0x80000000 == 0x80000000) == (v >= 0x80000000)
        && (v & 0x80000000 == 0 || v & 0x80000000 == 0x80000000)) by (bit_vector);
}

/// Waits for a token. The result is 0 or the reason to give up.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn wait_for_token(s: &Sem, time: *const Timespec, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>)
    -> (r: (i32, Tracked<Me>))
    requires of(s, inv), me.owes(inv.constant(), free()), named(me.id()),
    ensures
        r.1@.id() == me.id(), r.1@.owes(inv.constant(), if r.0 == 0 { took() } else { free() }),
        r.0 >= 0,
{
    let mut spins = 100u32;
    while spins != 0
        invariant of(s, inv),
        decreases spins,
    {
        if count(read(s, Tracked(inv)).0) != 0 || read_waiters(s, Tracked(inv)) != 0 {
            break;
        }
        pause();
        spins -= 1;
    }
    let tracked mut mine = me;
    loop
        invariant of(s, inv), duty(mine, inv.constant()), mine.id() == me.id(), named(me.id()),
    {
        let (taken, Tracked(rest)) = try_take(s, Tracked(inv), Tracked(mine));
        proof { mine = rest; }
        if taken {
            return (0, Tracked(mine));
        }
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            let _ = s.waiters.fetch_add_wrapping(Tracked(&mut c.waiters), 1);
            proof { mine = on_list(&mut c, mine, inv.constant(), before); }
        });
        let marker = park_marker();
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            let _marks = s.value.compare_exchange(Tracked(&mut c.value), 0, marker);
            proof {
                if _marks is Ok {
                    on_mark(&mut c, inv.constant(), before);
                }
            }
        });
        let mut e = malformed(time);
        if e == 0 {
            let (code, Tracked(after)) = park(s, time, Tracked(inv), Tracked(mine));
            e = code;
            proof { mine = after; }
        } else {
            let Tracked(after) = leave(s, Tracked(inv), Tracked(mine));
            proof { mine = after; }
        }
        if !retry(e) {
            return (e, Tracked(mine));
        }
    }
}

/// The thread leaves the count of waiters.
#[inline(always)]
fn leave(s: &Sem, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>) -> (r: Tracked<Me>)
    requires of(s, inv), listed_duty(me, inv.constant()),
    ensures
        r@.id() == me.id(), duty(r@, inv.constant()),
        me.owes(inv.constant(), listed()) ==> r@.owes(inv.constant(), free()),
{
    let tracked mut me = me;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        let _ = s.waiters.fetch_sub_wrapping(Tracked(&mut c.waiters), 1);
        proof { me = on_unlist(&mut c, me, inv.constant(), before); }
    });
    Tracked(me)
}

/// The result for C of a call that adds or takes one token.
spec fn answered(r: i32, before: Me, after: Me, k: Names, done: Counts) -> bool {
    &&& r == 0 || r == -1
    &&& after.id() == before.id()
    &&& after.owes(k, if r == 0 { done } else { free() })
}

#[inline(always)]
fn post_answer(s: &Sem, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>) -> (r: (i32, Tracked<Me>))
    requires of(s, inv), me.owes(inv.constant(), free()),
    ensures answered(r.0, me, r.1@, inv.constant(), posted()),
{
    let (done, Tracked(me), _) = post(s, Tracked(inv), Tracked(me));
    (if done { 0 } else { fail(75) }, Tracked(me))
}

#[inline(always)]
fn try_answer(s: &Sem, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>) -> (r: (i32, Tracked<Me>))
    requires of(s, inv), me.owes(inv.constant(), free()),
    ensures answered(r.0, me, r.1@, inv.constant(), took()),
{
    let (done, Tracked(me)) = try_take(s, Tracked(inv), Tracked(me));
    (if done { 0 } else { fail(11) }, Tracked(me))
}

#[inline(always)]
fn wait_answer(s: &Sem, time: *const Timespec, Tracked(inv): Tracked<&Shared>, Tracked(me): Tracked<Me>)
    -> (r: (i32, Tracked<Me>))
    requires of(s, inv), me.owes(inv.constant(), free()), named(me.id()),
    ensures answered(r.0, me, r.1@, inv.constant(), took()),
{
    let (r, Tracked(me)) = try_answer(s, Tracked(inv), Tracked(me));
    if r == 0 {
        return (0, Tracked(me));
    }
    let (e, Tracked(me)) = wait_for_token(s, time, Tracked(inv), Tracked(me));
    (if e == 0 { 0 } else { fail(e) }, Tracked(me))
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names native writable storage, unused by concurrent callers.
pub unsafe extern "C" fn sem_init(p: *mut Sem, shared: i32, value: u32) -> (r: i32)
    ensures r == if value <= 0x7fffffff { 0i32 } else { -1i32 },
{
    let Some((v, flag)) = initial(value, shared) else {
        return fail(22);
    };
    let (count, waiters, inv) = make(v, flag);
    // SAFETY: the caller's promise.
    unsafe { place(p, count, waiters, flag, inv) };
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn sem_destroy(_p: *mut Sem) -> (r: i32)
    ensures r == 0,
{
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore.
pub unsafe extern "C" fn sem_post(p: *mut Sem) -> (r: i32)
    ensures r == 0 || r == -1,
{
    // SAFETY: the caller's promise.
    let (s, Tracked(inv)) = unsafe { live(p) };
    let Tracked(call) = unsafe { caller() };
    let (r, Tracked(_me)) = post_answer(s, Tracked(inv), Tracked(begin(call, inv.constant())));
    assert(_me.owes(inv.constant(), if r == 0 { posted() } else { free() }));
    r
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore.
pub unsafe extern "C" fn sem_trywait(p: *mut Sem) -> (r: i32)
    ensures r == 0 || r == -1,
{
    // SAFETY: the caller's promise.
    let (s, Tracked(inv)) = unsafe { live(p) };
    let Tracked(call) = unsafe { caller() };
    let (r, Tracked(_me)) = try_answer(s, Tracked(inv), Tracked(begin(call, inv.constant())));
    assert(_me.owes(inv.constant(), if r == 0 { took() } else { free() }));
    r
}

/// The tokens that the semaphore had at some moment of the call.
#[inline(always)]
fn tokens_now(s: &Sem, Tracked(inv): Tracked<&Shared>) -> (r: (i32, Tracked<Past>))
    requires of(s, inv),
    ensures had(inv.constant(), r.1@, r.1@.room().v), r.0 == tokens(r.1@.room().v),
{
    let (v, past) = read(s, Tracked(inv));
    (count(v) as i32, past)
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore. Output points to a writable native int.
pub unsafe extern "C" fn sem_getvalue(p: *mut Sem, out: *mut i32) -> (r: i32)
    ensures r == 0,
{
    // SAFETY: the caller's promise.
    let (s, Tracked(inv)) = unsafe { live(p) };
    let (value, Tracked(_past)) = tokens_now(s, Tracked(inv));
    assert(had(inv.constant(), _past, _past.room().v) && value == tokens(_past.room().v));
    // SAFETY: the caller's promise.
    unsafe { store(out, value) };
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore and an optional immutable absolute realtime deadline.
pub unsafe extern "C" fn sem_timedwait(p: *mut Sem, time: *const Timespec) -> (r: i32)
    ensures r == 0 || r == -1,
{
    // SAFETY: the caller's promise.
    let (s, Tracked(inv)) = unsafe { live(p) };
    let Tracked(call) = unsafe { caller() };
    let tracked me = begin(call, inv.constant());
    // Even immediately available tokens or malformed deadlines cannot bypass
    // already-enabled, pending cancellation. No token or waiter is owned yet.
    cancellation_point(Ghost(inv.constant()), Tracked(&me));
    let (r, Tracked(_me)) = wait_answer(s, time, Tracked(inv), Tracked(me));
    assert(_me.owes(inv.constant(), if r == 0 { took() } else { free() }));
    r
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore.
pub unsafe extern "C" fn sem_wait(p: *mut Sem) -> (r: i32)
    ensures r == 0 || r == -1,
{
    // SAFETY: the caller's promise, and no deadline.
    unsafe { sem_timedwait(p, ptr::null()) }
}
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
