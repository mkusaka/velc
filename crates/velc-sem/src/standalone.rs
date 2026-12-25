#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    mem::{MaybeUninit, align_of, offset_of, size_of},
    ptr,
};
use vstd::{atomic::PAtomicU32, invariant::open_atomic_invariant, prelude::*};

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
    pub struct Share;
}
#[cfg(not(verus_keep_ghost))]
use shared::{Share, Shared};
#[cfg(verus_keep_ghost)]
use {ledger::*, shared::*, steps::*};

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
    fn __errno_location() -> *mut i32;
}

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

fn fail(e: i32) -> i32 {
    unsafe { __errno_location().write(e) };
    -1
}
fn futex(p: *mut u32, op: usize, value: u32, time: *const Timespec) -> i32 {
    let out;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")202usize=>out,in("rdi")p,in("rsi")op,
        in("rdx")value as usize,in("r10")time,in("r8")0usize,in("r9")u32::MAX as usize,
        lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(202usize),
                crate::arch::Word::word(p),
                crate::arch::Word::word(op),
                crate::arch::Word::word(value as usize),
                crate::arch::Word::word(time),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(u32::MAX as usize),
            ) as _;
        }
    }
    error(out)
}
fn futex_native(p: *mut u32, op: usize, value: u32, time: *const Timespec) -> i32 {
    let e = futex(p, op, value, time);
    if e == 38 && op & 128 != 0 {
        futex(p, op & !128, value, time)
    } else {
        e
    }
}
verus! {
/// The word of a semaphore as the kernel sees it.
uninterp spec fn address(value: int) -> *mut u32;

/// `inv` holds the ghost state of this semaphore.
spec fn of(s: &Sem, inv: &Shared) -> bool {
    inv.constant().value == s.value.id() && inv.constant().waiters == s.waiters.id()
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

#[verifier::external_body]
#[inline(always)]
fn word(s: &Sem) -> (r: *mut u32)
    ensures r == address(s.value.id()),
{
    ptr::from_ref(&s.value).cast::<u32>().cast_mut()
}

/// Sleeps while the word is the marker, as one `sleep_step`. A thread that
/// left the queue by itself gets an error. After 0 it may have been woken.
#[verifier::external_body]
#[inline(always)]
fn park(s: &Sem, time: *const Timespec, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: (i32, Tracked<Share>))
    requires of(s, inv), share.has(inv.constant().book, free()),
    ensures r.0 == 0 ==> duty(r.1@, inv.constant()), r.0 != 0 ==> r.1@.has(inv.constant().book, free()),
{
    (sleep(s, time, Tracked(inv)), Tracked::assume_new())
}

/// Wakes `n` threads, as a `wake_one_step` or `wake_all_step`. The kernel uses
/// the address only: the semaphore may be gone already.
#[verifier::external_body]
#[inline(always)]
fn wake(at: *mut u32, flag: u32, n: u32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires at == address(inv.constant().value), n != 0, share.has(inv.constant().book, owed(n)),
    ensures r@.has(inv.constant().book, posted()),
{
    let _ = futex_native(at, flag as usize | 1, n, ptr::null());
    Tracked::assume_new()
}

#[verifier::external_body]
#[inline(always)]
fn malformed(time: *const Timespec) -> i32 {
    if time.is_null() {
        0
    } else {
        // SAFETY: the caller gave a readable deadline.
        let t = unsafe { &*time };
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

#[inline(always)]
fn read(s: &Sem, Tracked(inv): Tracked<&Shared>) -> u32
    requires of(s, inv),
{
    let v;
    open_atomic_invariant!(inv => c => { v = s.value.load(Tracked(&c.value)); });
    v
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
fn try_take(s: &Sem, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: (bool, Tracked<Share>))
    requires of(s, inv), duty(share, inv.constant()),
    ensures r.1@.has(inv.constant().book, if r.0 { took() } else { free() }),
{
    let tracked mut share = share;
    loop
        invariant of(s, inv), duty(share, inv.constant()),
    {
        let v;
        open_atomic_invariant!(inv => c => {
            v = s.value.load(Tracked(&c.value));
            proof {
                if tokens(v) == 0 {
                    share = on_miss(&mut c, share, inv.constant());
                }
            }
        });
        let Some(next) = take(v) else {
            return (false, Tracked(share));
        };
        let done;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            done = s.value.compare_exchange_weak(Tracked(&mut c.value), v, next);
            proof {
                if done is Ok {
                    share = on_take(&mut c, share, inv.constant(), before);
                }
            }
        });
        if done.is_ok() {
            return (true, Tracked(share));
        }
    }
}

#[inline(always)]
fn try_once(s: &Sem, Tracked(inv): Tracked<&Shared>) -> bool
    requires of(s, inv),
{
    try_take(s, Tracked(inv), Tracked(no_share(inv.constant().book))).0
}

/// Adds one token and wakes whom the new state needs awake. False: no room.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn post(s: &Sem, Tracked(inv): Tracked<&Shared>) -> (r: (bool, Tracked<Share>))
    requires of(s, inv),
    ensures r.1@.has(inv.constant().book, if r.0 { posted() } else { free() }),
{
    // Capture mode and raw address before publishing the token.
    let flag = s.flag;
    let at = word(s);
    loop
        invariant of(s, inv), at == address(inv.constant().value),
    {
        let v = read(s, Tracked(inv));
        let w = read_waiters(s, Tracked(inv));
        let Some((next, n)) = publish(v, w) else {
            return (false, Tracked(no_share(inv.constant().book)));
        };
        proof { marked(v); marked(next); }
        let tracked mut share = no_share(inv.constant().book);
        let done;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            done = s.value.compare_exchange_weak(Tracked(&mut c.value), v, next);
            proof {
                if done is Ok {
                    share = on_post(&mut c, inv.constant(), before, n);
                }
            }
        });
        if done.is_ok() {
            if n != 0 {
                let Tracked(rest) = wake(at, flag, n, Tracked(inv), Tracked(share));
                proof { share = rest; }
            }
            return (true, Tracked(share));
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
fn wait_for_token(s: &Sem, time: *const Timespec, Tracked(inv): Tracked<&Shared>) -> (r: (i32, Tracked<Share>))
    requires of(s, inv),
    ensures r.1@.has(inv.constant().book, if r.0 == 0 { took() } else { free() }),
{
    let mut spins = 100u32;
    while spins != 0
        invariant of(s, inv),
        decreases spins,
    {
        if count(read(s, Tracked(inv))) != 0 || read_waiters(s, Tracked(inv)) != 0 {
            break;
        }
        pause();
        spins -= 1;
    }
    let tracked mut share = no_share(inv.constant().book);
    loop
        invariant of(s, inv), duty(share, inv.constant()),
    {
        let (taken, Tracked(rest)) = try_take(s, Tracked(inv), Tracked(share));
        if taken {
            return (0, Tracked(rest));
        }
        open_atomic_invariant!(inv => c => { let _ = s.waiters.fetch_add_wrapping(Tracked(&mut c.waiters), 1); });
        let marker = park_marker();
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            let _marks = s.value.compare_exchange(Tracked(&mut c.value), 0, marker);
            proof {
                if _marks is Ok {
                    on_mark(&c, inv.constant(), before);
                }
            }
        });
        let mut e = malformed(time);
        if e == 0 {
            let (code, Tracked(after)) = park(s, time, Tracked(inv), Tracked(rest));
            e = code;
            proof { share = after; }
        } else {
            leave(s, Tracked(inv));
            proof { share = rest; }
        }
        if !retry(e) {
            return (e, Tracked(share));
        }
    }
}

#[inline(always)]
fn leave(s: &Sem, Tracked(inv): Tracked<&Shared>)
    requires of(s, inv),
{
    open_atomic_invariant!(inv => c => { let _ = s.waiters.fetch_sub_wrapping(Tracked(&mut c.waiters), 1); });
}
}

/// The parked wait is a cancellation point. While masked it reports ECANCELED,
/// so the waiter count can be dropped before the thread goes away.
fn sleep(s: &Sem, time: *const Timespec, inv: Tracked<&Shared>) -> i32 {
    let mut mode = 0;
    // SAFETY: the calling thread's own mode and a live stack word.
    unsafe {
        pthread_setcancelstate(2, &raw mut mode);
        if mode != 0 {
            pthread_setcancelstate(mode, ptr::null_mut());
        }
    }
    let wait = |op: usize| {
        // SAFETY: a futex wait on the live semaphore word.
        error(unsafe {
            __velc_syscall_cp(
                202,
                word(s).addr(),
                op,
                park_marker() as usize,
                time.addr(),
                0,
                u32::MAX as usize,
            )
        })
    };
    let op = wait_op(!time.is_null(), s.flag);
    let mut e = wait(op);
    if e == 38 && op & 128 != 0 {
        e = wait(op & !128);
    }
    leave(s, inv);
    if mode == 0 {
        // SAFETY: restores the mode replaced above.
        unsafe {
            pthread_setcancelstate(0, ptr::null_mut());
            if e == 125 {
                pthread_testcancel();
            }
        }
    }
    e
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names native writable storage, unused by concurrent callers.
pub unsafe extern "C" fn sem_init(p: *mut Sem, shared: i32, value: u32) -> i32 {
    let Some((v, flag)) = initial(value, shared) else {
        return fail(22);
    };
    unsafe {
        (&raw mut (*p).value).write(PAtomicU32::new(v).0);
        (&raw mut (*p).waiters).write(PAtomicU32::new(0).0);
        (&raw mut (*p).flag).write(flag);
    }
    0
}
#[unsafe(no_mangle)]
pub extern "C" fn sem_destroy(_p: *mut Sem) -> i32 {
    0
}

#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore.
pub unsafe extern "C" fn sem_post(p: *mut Sem) -> i32 {
    // SAFETY: the caller's promise.
    let (s, inv) = unsafe { live(p) };
    if post(s, inv).0 { 0 } else { fail(75) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore.
pub unsafe extern "C" fn sem_trywait(p: *mut Sem) -> i32 {
    // SAFETY: the caller's promise.
    let (s, inv) = unsafe { live(p) };
    if try_once(s, inv) { 0 } else { fail(11) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore. Output points to a writable native int.
pub unsafe extern "C" fn sem_getvalue(p: *mut Sem, out: *mut i32) -> i32 {
    // SAFETY: the caller's promise.
    let (s, inv) = unsafe { live(p) };
    unsafe { out.write(count(read(s, inv)) as i32) };
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore and an optional immutable absolute realtime deadline.
pub unsafe extern "C" fn sem_timedwait(p: *mut Sem, time: *const Timespec) -> i32 {
    // Even immediately available tokens or malformed deadlines cannot bypass
    // already-enabled, pending cancellation. No token or waiter is owned yet.
    unsafe { pthread_testcancel() };
    // SAFETY: the caller's promise.
    let (s, inv) = unsafe { live(p) };
    if try_once(s, inv) {
        return 0;
    }
    let _ = fail(11);
    match wait_for_token(s, time, inv).0 {
        0 => 0,
        e => fail(e),
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized semaphore.
pub unsafe extern "C" fn sem_wait(p: *mut Sem) -> i32 {
    unsafe { sem_timedwait(p, ptr::null()) }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
