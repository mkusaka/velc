#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc, clippy::manual_range_contains)]
#[cfg(verus_keep_ghost)]
use caller::End;
use caller::Span;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::c_void,
    mem::{offset_of, size_of},
    ptr,
    sync::atomic::{AtomicI32, Ordering},
};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::auxv;
use velc_base::caller;
use velc_lock::sleeping::Lock;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write, ptr_ref},
};
mod nice;
mod reference_disposition;
mod sched_reference;

#[repr(C)]
pub struct Thread {
    prefix: [usize; 6],
    tid: AtomicI32,
    errno: i32,
    phase: AtomicI32,
    cancel: i32,
    options: [u8; 8],
    stack_map: usize,
    stack_length: usize,
    stack_top: usize,
    stack_size: usize,
    guard: usize,
    result: usize,
    cancel_buf: usize,
    tsd: usize,
    robust: [usize; 3],
    h_errno: i32,
    timer: i32,
    locale: usize,
    signal_lock: AtomicI32,
    tsd_used: i32,
    dlerror: usize,
    stdio: usize,
    extension: [usize; 15],
}
#[repr(C)]
pub struct ThreadAttr {
    size: usize,
    guard: usize,
    top: usize,
    detach: i32,
    inherit: i32,
    policy: i32,
    priority: i32,
    reserved: [i32; 4],
}
const _: () = assert!(
    size_of::<Thread>() == 320
        && offset_of!(Thread, tid) == 48
        && offset_of!(Thread, phase) == 56
        && offset_of!(Thread, stack_top) == 88
        && offset_of!(Thread, stack_size) == 96
        && offset_of!(Thread, guard) == 104
        && offset_of!(Thread, signal_lock) == 176
        && size_of::<ThreadAttr>() == 56
        && offset_of!(ThreadAttr, detach) == 24
        && offset_of!(ThreadAttr, reserved) == 40
);

unsafe extern "C" {
    fn __velc_self() -> *mut Thread;
    fn __velc_initial_auxv() -> *const usize;
    fn __errno_location() -> *mut i32;
    fn _Exit(status: i32) -> !;
}

verus! {
fn error(r:usize)->(e:i32)
 ensures if r>=usize::MAX-4094 {1<=e<=4095 && r as int + e as int == usize::MAX as int+1} else {e==0}
{ if r>=usize::MAX-4094 { (usize::MAX-r+1) as i32 } else {0} }

/// The end of the page that holds the address before `p`.
fn aligned_top(p:usize,page:usize)->(r:Option<usize>)
 requires page>0
 ensures r.is_none() <==> p > usize::MAX-(page-1),
         r.is_some() ==> r.unwrap()%page==0 && p<=r.unwrap() <= p+(page-1)
{
    let n=p.checked_add(page-1);
    if let Some(n)=n {
        let top=n-n%page;
        proof {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(n as int,page as int);
            vstd::arithmetic::div_mod::lemma_mod_multiples_basic(n as int/page as int,page as int);
            assert(top as int==(n as int/page as int)*page) by(nonlinear_arith)
                requires top as int==n as int-n as int%page as int,
                    n as int==page as int*(n as int/page as int)+n as int%page as int;
        }
        Some(top)
    } else { None }
}

fn stack_step(top:usize, extent:usize, page:usize)->(a:Option<usize>)
    ensures a.is_some() <==> extent as int + page <= top,
            a.is_some() ==> a.unwrap() as int + extent as int + page == top,
{
    if extent<=top && top-extent>=page {Some(top-extent-page)} else {None}
}

fn name_admission(limit:usize)->(ok:bool)
    ensures ok <==> limit >= 16
{ limit>=16 }

fn trace_end(count:usize, buffer:usize)->(i:Option<usize>)
    ensures i.is_some() <==> 1 <= count <= buffer,
            i.is_some() ==> i.unwrap()<buffer && i.unwrap()+1 == count
{ if count!=0 && count<=buffer {Some(count-1)} else {None} }

fn tail_count(n:usize, cap:usize)->(r:Option<usize>)
    ensures r.is_some() <==> n<=cap,
            r.is_some() ==> r.unwrap()+n == cap
{ cap.checked_sub(n) }

// On kernel success, zero exactly [raw, cap). An impossible success size
// beyond the submitted window is EIO; either error route has no fill plan.
#[inline(always)]
fn affinity_tail(raw:usize,cap:usize)->(r:Result<(usize,usize),i32>)
    ensures if raw>=usize::MAX-4094 {
        r.is_err() && 1<=r.unwrap_err()<=4095
            && raw as int+r.unwrap_err() as int==usize::MAX as int+1
      } else if raw>cap {r==Err(5i32)}
      else {
        r.is_ok() && r.unwrap().0==raw
            && r.unwrap().0 as int+r.unwrap().1 as int==cap as int
            && (r.unwrap().1==0 <==> raw==cap)
      }
{
    let e=error(raw);
    if e!=0 {return Err(e);}
    match tail_count(raw,cap) {
        Some(fill)=>Ok((raw,fill)),
        None=>Err(5),
    }
}

// The pthread entry returns a positive error directly. The sched entry
// passes this negative word to the existing Linux errno publication path.
#[inline(always)]
fn affinity_errno_word(e:i32)->(r:usize)
    ensures r as int==if e<=0 {-(e as int)}else{usize::MAX as int+1-e as int}
{
    if e<=0 {(-(e as i64)) as usize} else {usize::MAX-((e as usize)-1)}
}

fn detach_state(phase:i32)->(r:i32)
    ensures r==if phase >= 3 {1i32} else {0i32}
{ if phase>=3 {1} else {0} }

fn name_unchecked_len(a:usize)->(r:bool)
    ensures r <==> a <= 15
{a<=15}

/// The length of a name, or 16 if it is longer.
#[inline(always)]
fn short(name:&Span<'_,u8>)->(n:usize)
    requires name.left()==16
    ensures n==name.rest().len(), n<=16
{
    let mut n=0usize;
    proof { name.limits(); name.apart(); }
    while n<16 && name.item(n)!=0
        invariant n<=name.rest().len()<=16, name.left()==16,
            forall|i:int| 0<=i<name.rest().len() ==> !(#[trigger] name.rest()[i]).end(),
        ensures n==name.rest().len(),
        decreases 16-n
    { n+=1; }
    n
}

fn digit(v:u32)->(b:u8)
 ensures b >= 48 && b <= 57, b as int == 48 + (v%10) as int
{ 48 + (v%10) as u8 }

fn decimal_window(digits:usize)->(r:Option<usize>)
 ensures r.is_some() <==> 1<=digits<=10,
         r.is_some() ==> r.unwrap()==16+digits && r.unwrap()+6 <= 34
{if 1<=digits && digits<=10 {Some(16+digits)} else {None}}
#[derive(Clone,Copy)]
enum SchedCall { Yield, Min, Max, Interval, Cpu }
fn sched_number(op:SchedCall)->(n:usize)
 ensures n==match op {SchedCall::Yield=>24usize,SchedCall::Min=>147usize,
    SchedCall::Max=>146usize,SchedCall::Interval=>148usize,SchedCall::Cpu=>309usize}
{match op{SchedCall::Yield=>24,SchedCall::Min=>147,SchedCall::Max=>146,SchedCall::Interval=>148,SchedCall::Cpu=>309}}

fn set_affinity_plan(n:usize)->(call:(usize,usize))
 ensures call==(203usize,n)
{(203,n)}

fn schedule_request(policy:Option<i32>,tid:usize,p:usize)->(r:(usize,[usize;6]))
    ensures match policy {
        Some(v)=>r.0==144 && r.1[0]==tid && r.1[2]==p
              && r.1[1] as int==if v>=0{v as int}else{usize::MAX as int+v as int+1},
        None=>r.0==142 && r.1[0]==tid && r.1[1]==p && r.1[2]==0,
    }
{
    match policy {Some(v)=>(144,[tid,sched_word(v),p,0,0,0]),None=>(142,[tid,p,0,0,0,0])}
}

// The kernel writes sched_param only for SYS_sched_getparam.  The policy
// syscall consumes the same selected thread ID without a userspace output.
#[inline(always)]
fn schedule_query(tid:usize,param:Option<usize>)->(q:(usize,[usize;6]))
    ensures q.1[0]==tid, forall|i:int| 2<=i<6 ==> q.1[i]==0,
      match param {Some(addr)=>q.0==143 && q.1[1]==addr,None=>q.0==145 && q.1[1]==0},
{
    match param {Some(addr)=>(143,[tid,addr,0,0,0,0]),None=>(145,[tid,0,0,0,0,0])}
}

fn sched_word(v:i32)->(n:usize)
 ensures n as int==if v>=0{v as int}else{usize::MAX as int+v as int+1}
{if v>=0 {v as usize}else{usize::MAX-((-1i64-v as i64) as usize)}}

#[allow(clippy::identity_op)]
fn count_byte(v:u8)->(r:u8)
 ensures r<=8, r==((v>>0)&1)+((v>>1)&1)+((v>>2)&1)+((v>>3)&1)+
                  ((v>>4)&1)+((v>>5)&1)+((v>>6)&1)+((v>>7)&1)
{
    assert(((v>>0)&1)<=1 && ((v>>1)&1)<=1 && ((v>>2)&1)<=1 && ((v>>3)&1)<=1 && ((v>>4)&1)<=1 && ((v>>5)&1)<=1 && ((v>>6)&1)<=1 && ((v>>7)&1)<=1) by(bit_vector);
    ((v>>0)&1)+((v>>1)&1)+((v>>2)&1)+((v>>3)&1)+
          ((v>>4)&1)+((v>>5)&1)+((v>>6)&1)+((v>>7)&1)
}
fn count_step(prior:u32,byte:u8)->(r:u32)
 ensures r as int == (prior as int + count_byte_spec(byte)) % 0x100000000int
{
    let n=count_byte(byte) as u32;
    assert(n as int==count_byte_spec(byte));
    let r=prior.wrapping_add(n);
    assert(r as int == (prior as int+n as int)%0x100000000int)
        by(nonlinear_arith) requires r as int == if prior as int+n as int<=u32::MAX as int {
                prior as int+n as int
            }else{prior as int+n as int-0x100000000int},
            0<=prior as int<=u32::MAX as int,0<=n as int<=8;
    r
}
#[allow(clippy::identity_op)]
spec fn count_byte_spec(v:u8)->int
{ (((v>>0)&1)+((v>>1)&1)+((v>>2)&1)+((v>>3)&1)+((v>>4)&1)+((v>>5)&1)+((v>>6)&1)+((v>>7)&1)) as int }

// Mathematical population count before narrowing to the C result type.
spec fn cpu_prefix(cells: caller::Cells<u8>, n: nat) -> int
    decreases n,
{
    if n == 0 { 0 } else {
        cpu_prefix(cells, (n - 1) as nat) + count_byte_spec(cells.map[n - 1].value())
    }
}
fn cpu_count(set: *const u8, size: usize, Tracked(cells): Tracked<&caller::Cells<u8>>) -> (r: u32)
    requires caller::holds(*cells, set as *mut u8, size as int), caller::valued(*cells, size as int),
    ensures r as int == cpu_prefix(*cells, size as nat) % 0x100000000int,
{
    let mut i = 0usize;
    let mut total = 0u32;
    while i < size
        invariant i <= size, total as int == cpu_prefix(*cells, i as nat) % 0x100000000int,
            caller::holds(*cells, set as *mut u8, size as int), caller::valued(*cells, size as int),
        decreases size - i,
    {
        let n = i + 1;
        let byte = *caller::look(set, i, Ghost(size as int), Tracked(cells));
        reveal_with_fuel(cpu_prefix, 1);
        assert(cpu_prefix(*cells, n as nat) == cpu_prefix(*cells, i as nat) + count_byte_spec(byte));
        proof {
            vstd::arithmetic::div_mod::lemma_add_mod_noop_right(
                count_byte_spec(byte), cpu_prefix(*cells, i as nat), 0x100000000int,
            );
        }
        total = count_step(total, byte);
        i = n;
    }
    total
}

fn thread_cpu_clock(tid:i32)->(id:i32)
    ensures (id as int+(if id<0{4294967296int}else{0int}))==((-tid as int-1)*8+6)%4294967296
{
    let x=(-1i64-tid as i64)*8+6;
    let shifted=x+17179869184i64;
    let word=shifted%4294967296i64;
    proof {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(shifted as int,4294967296);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            x as int,4294967296,shifted as int/4294967296-4,word as int);
    }
    if word>i32::MAX as i64{(word-4294967296i64) as i32}else{word as i32}
}

}

fn raw(n: usize, a: [usize; 6]) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax") n=>r, in("rdi") a[0], in("rsi") a[1],in("rdx") a[2],
        in("r10") a[3], in("r8") a[4],in("r9") a[5],out("rcx") _,out("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a[0]),
                crate::arch::Word::word(a[1]),
                crate::arch::Word::word(a[2]),
                crate::arch::Word::word(a[3]),
                crate::arch::Word::word(a[4]),
                crate::arch::Word::word(a[5]),
            ) as _;
        }
    }
    r
}

unsafe fn with_tid(target: *mut Thread, missing: i32, f: impl FnOnce(usize) -> i32) -> i32 {
    if target == unsafe { __velc_self() } {
        return f(raw(186, [0; 6]));
    }
    unsafe { with_locked_tid(target, missing, u64::MAX, f) }
}

// The native exit path clears tid while holding the same signal_lock.
// The caller must keep the pthread handle valid throughout this operation.
unsafe fn with_locked_tid(
    target: *mut Thread,
    missing: i32,
    mask: u64,
    f: impl FnOnce(usize) -> i32,
) -> i32 {
    let old = &mut 0u64;
    let e = error(raw(
        14,
        [
            0,
            (&raw const mask).expose_provenance(),
            old as *mut u64 as usize,
            8,
            0,
            0,
        ],
    ));
    if e != 0 {
        return e;
    }
    let lock = Lock::from_word(unsafe { &(*target).signal_lock });
    let key = lock.acquire();
    let tid = unsafe { (*target).tid.load(Ordering::Acquire) };
    let result = if tid > 0 { f(tid as usize) } else { missing };
    lock.release(key);
    if raw(14, [2, (&raw const *old).expose_provenance(), 0, 8, 0, 0]) != 0 {
        unsafe { _Exit(127) }
    }
    result
}

fn main_stack() -> (usize, usize) {
    let p = unsafe { __velc_initial_auxv() }.addr();
    let page = auxv::value(6).max(4096);
    let Some(top) = aligned_top(p, page).filter(|x| *x >= page) else {
        return (0, 0);
    };
    let mut extent = page;
    // One byte for each page of 4096 bytes: more than there are pages.
    let mut present = [0u8; 256];
    while let Some(address) = stack_step(top, extent, page) {
        if raw(
            27,
            [
                address,
                page.min(present.len() * 4096),
                present.as_mut_ptr().expose_provenance(),
                0,
                0,
                0,
            ],
        ) != 0
        {
            break;
        }
        extent += page;
    }
    (top, extent)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_getattr_np(target: *mut Thread, out: *mut ThreadAttr) -> i32 {
    let (mut top, mut size, guard, detach) = unsafe {
        (
            (*target).stack_top,
            (*target).stack_size,
            (*target).guard,
            detach_state((*target).phase.load(Ordering::Acquire)),
        )
    };
    if top == 0 {
        (top, size) = main_stack();
    }
    unsafe {
        out.write(ThreadAttr {
            top,
            size,
            guard,
            detach,
            inherit: 0,
            policy: 0,
            priority: 0,
            reserved: [0; 4],
        })
    };
    0
}

fn comm_path(tid: usize) -> [u8; 34] {
    let mut a = [0u8; 34];
    let prefix = b"/proc/self/task/";
    for (i, b) in prefix.iter().enumerate() {
        a[i] = *b;
    }
    let mut backwards = [0; 10];
    let mut tid = tid as u32;
    let mut n = 0;
    for b in &mut backwards {
        *b = digit(tid);
        n += 1;
        tid /= 10;
        if tid == 0 {
            break;
        }
    }
    for (dst, src) in a
        .iter_mut()
        .skip(16)
        .take(10)
        .zip(backwards.iter().take(n).rev())
    {
        *dst = *src;
    }
    if let Some(start) = decimal_window(n) {
        for (dst, src) in a.iter_mut().skip(start).zip(b"/comm\0".iter()) {
            *dst = *src;
        }
    }
    a
}

fn name_syscall(r: usize) -> i32 {
    let e = error(r);
    if e != 0 {
        unsafe { __errno_location().write(e) }
    }
    e
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_getname_np(target: *mut Thread, name: *mut u8, len: usize) -> i32 {
    if !name_admission(len) {
        return 34;
    }
    if target == unsafe { __velc_self() } {
        return name_syscall(raw(157, [16, name.expose_provenance(), 0, 0, 0, 0]));
    }
    unsafe {
        with_tid(target, 2, |tid| {
            let path = comm_path(tid);
            let fd = raw(
                257,
                [
                    (-100isize) as usize,
                    path.as_ptr().expose_provenance(),
                    0x80000,
                    0,
                    0,
                    0,
                ],
            );
            let e = name_syscall(fd);
            if e != 0 {
                return e;
            }
            let got = raw(0, [fd, name.expose_provenance(), len, 0, 0, 0]);
            let e = name_syscall(got);
            let _ = raw(3, [fd, 0, 0, 0, 0, 0]);
            if e != 0 {
                return e;
            }
            if let Some(i) = trace_end(got, len) {
                name.add(i).write(0);
                0
            } else {
                name_syscall((-5isize) as usize)
            }
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setname_np(target: *mut Thread, name: *const u8) -> i32 {
    // SAFETY: the string of the caller, of which 16 bytes are read at most.
    let len = short(&unsafe { Span::new(name, 16) });
    if !name_unchecked_len(len) {
        return 34;
    }
    if target == unsafe { __velc_self() } {
        return name_syscall(raw(157, [15, name.expose_provenance(), 0, 0, 0, 0]));
    }
    unsafe {
        with_tid(target, 2, |tid| {
            let path = comm_path(tid);
            let fd = raw(
                257,
                [
                    (-100isize) as usize,
                    path.as_ptr().expose_provenance(),
                    0x80001,
                    0,
                    0,
                    0,
                ],
            );
            let e = name_syscall(fd);
            if e != 0 {
                return e;
            }
            let e = name_syscall(raw(1, [fd, name.expose_provenance(), len, 0, 0, 0]));
            let _ = raw(3, [fd, 0, 0, 0, 0, 0]);
            e
        })
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_getschedparam(
    target: *mut Thread,
    policy: *mut i32,
    param: *mut c_void,
) -> i32 {
    unsafe {
        with_tid(target, 3, |tid| {
            let (nr, words) = schedule_query(tid, Some(param.expose_provenance()));
            let e = error(raw(nr, words));
            if e != 0 {
                return e;
            }
            let (nr, words) = schedule_query(tid, None);
            policy.write(raw(nr, words) as i32);
            0
        })
    }
}
fn affinity(tid: usize, n: usize, buf: *mut u8) -> i32 {
    let r = raw(204, [tid, n, buf.expose_provenance(), 0, 0, 0]);
    let (offset, fill) = match affinity_tail(r, n) {
        Ok(range) => range,
        Err(e) => return e,
    };
    if fill != 0 {
        unsafe { ptr::write_bytes(buf.add(offset), 0, fill) };
    }
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_getaffinity_np(
    target: *mut Thread,
    n: usize,
    buf: *mut u8,
) -> i32 {
    unsafe { with_tid(target, 3, |tid| affinity(tid, n, buf)) }
}
#[unsafe(no_mangle)]
pub extern "C" fn sched_getaffinity(pid: i32, n: usize, buf: *mut u8) -> i32 {
    if name_syscall(affinity_errno_word(affinity(
        (pid as isize) as usize,
        n,
        buf,
    ))) == 0
    {
        0
    } else {
        -1
    }
}
core::arch::global_asm!(".hidden __velc_self", ".hidden __velc_initial_auxv");

#[repr(C)]
pub struct SchedTimespec {
    sec: i64,
    nsec: i64,
}
const _: () = assert!(size_of::<SchedTimespec>() == 16 && offset_of!(SchedTimespec, nsec) == 8);
fn sched_status(r: usize) -> i32 {
    if name_syscall(r) == 0 { r as i32 } else { -1 }
}
#[unsafe(no_mangle)]
pub extern "C" fn sched_yield() -> i32 {
    sched_status(raw(sched_number(SchedCall::Yield), [0; 6]))
}
#[unsafe(no_mangle)]
pub extern "C" fn sched_get_priority_min(policy: i32) -> i32 {
    sched_status(raw(
        sched_number(SchedCall::Min),
        [sched_word(policy), 0, 0, 0, 0, 0],
    ))
}
#[unsafe(no_mangle)]
pub extern "C" fn sched_get_priority_max(policy: i32) -> i32 {
    sched_status(raw(
        sched_number(SchedCall::Max),
        [sched_word(policy), 0, 0, 0, 0, 0],
    ))
}
/// # Safety
/// out must be writable for a native timespec. Only inspect authorized targets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sched_rr_get_interval(pid: i32, out: *mut SchedTimespec) -> i32 {
    sched_status(raw(
        sched_number(SchedCall::Interval),
        [sched_word(pid), out.expose_provenance(), 0, 0, 0, 0],
    ))
}
#[unsafe(no_mangle)]
pub extern "C" fn sched_getcpu() -> i32 {
    let mut cpu = 0u32;
    let status = sched_status(raw(
        sched_number(SchedCall::Cpu),
        [(&raw mut cpu).expose_provenance(), 0, 0, 0, 0, 0],
    ));
    if status == 0 { cpu as i32 } else { status }
}
verus! {
#[inline(always)]
pub closed spec fn affinity_count(cells: caller::Cells<u8>, size: nat) -> i32 {
    (cpu_prefix(cells, size) % 0x100000000int) as u32 as i32
}

/// # Safety
/// A nonzero size requires a live, initialized, readable byte range of that
/// size in one allocation. No other access may change its bytes during the call.
/// A zero size does not access the pointer or borrow storage.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __sched_cpucount(size: usize, set: *const u8,
    Tracked(cells): Tracked<Option<&caller::Cells<u8>>>) -> (r: i32)
    requires size != 0 ==> size <= isize::MAX && cells is Some &&
        caller::aligned(set as *mut u8) && caller::holds(*cells->0, set as *mut u8, size as int) &&
        caller::valued(*cells->0, size as int),
    ensures r == if size == 0 { 0i32 } else { affinity_count(*cells->0, size as nat) },
{
    if size == 0 {
        return 0;
    }
    let tracked cells = cells.tracked_unwrap();
    cpu_count(set, size, Tracked(cells)) as i32
}
}
const _: () = assert!(core::mem::size_of::<Tracked<Option<&caller::Cells<u8>>>>() == 0);

verus! {
/// # Safety
/// The thread handle must still identify an owned live or unjoined native
/// TCB and output must be writable. The ID is not a reference to the task:
/// the kernel may subsequently reject it after the thread exits.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_getcpuclockid(target: *const u8, out: *mut i32,
    Tracked(t): Tracked<&PointsTo<AtomicI32>>, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires target@.addr + 48 <= usize::MAX, t.is_init(),
        t.ptr() == target.with_addr((target@.addr + 48) as usize) as *mut AtomicI32,
        old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(),
        final(p).value() as int % 8 == 6,
{
    let field = ptr_ref(target.with_addr(target.addr() + 48) as *const AtomicI32, Tracked(t));
    let tid = field.load(Ordering::Relaxed);
    ptr_mut_write(out, Tracked(p), thread_cpu_clock(tid));
    0
}
}

/// # Safety
/// The caller supplies the native CPU-set window readable for this syscall.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sched_setaffinity(pid: i32, n: usize, buf: *const u8) -> i32 {
    let (nr, size) = set_affinity_plan(n);
    sched_status(raw(
        nr,
        [sched_word(pid), size, buf.expose_provenance(), 0, 0, 0],
    ))
}

/// # Safety
/// A live, caller-owned pthread handle and readable sched_param are required.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setschedparam(
    target: *mut Thread,
    policy: i32,
    param: *const i32,
) -> i32 {
    unsafe {
        with_locked_tid(target, 3, 0xffff_fffc_7fff_ffff, |tid| {
            let (nr, words) = schedule_request(Some(policy), tid, param.expose_provenance());
            error(raw(nr, words))
        })
    }
}

/// # Safety
/// A live, caller-owned pthread handle is required.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setschedprio(target: *mut Thread, prio: i32) -> i32 {
    unsafe {
        with_locked_tid(target, 3, 0xffff_fffc_7fff_ffff, |tid| {
            let (nr, words) = schedule_request(None, tid, (&raw const prio).expose_provenance());
            error(raw(nr, words))
        })
    }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/thread_meta.rs"]
mod bounded;
