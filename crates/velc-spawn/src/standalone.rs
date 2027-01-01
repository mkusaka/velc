#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::{c_char, c_void},
    mem::{MaybeUninit, offset_of},
    ptr,
};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write},
};
mod actions;
use velc_base::caller;
mod child;
use actions::{Action, Actions, Order, Walk};
use child::{Program, Strings, Wishes, close};
use velc_base::errno;
use velc_base::heap;

#[cfg(verus_keep_ghost)]
use vstd::std_specs::maybe_uninit::MaybeUninitAdditionalSpecFns;

verus! {
// sigemptyset initializes only the low word. Copy the rest without reading integers.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Sigset {
    pub low: u64,
    pub tail: [MaybeUninit<u64>; 15],
}

#[repr(C)]
pub struct Attr {
    pub flags: i32,
    pub pgroup: i32,
    pub defaults: Sigset,
    pub mask: Sigset,
    pub priority: i32,
    pub policy: i32,
    pub function: usize,
    pub rest: [u8; 56],
}
}
// U3: the caller's write permissions do not occupy argument slots.
const _: () = {
    assert!(size_of::<Tracked<&mut PointsTo<Attr>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<i16>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<i32>>>() == 0);
    assert!(size_of::<Tracked<&mut PointsTo<Sigset>>>() == 0);
    assert!(size_of::<Tracked<&mut caller::Cells<*mut Action>>>() == 0);
};
const _: () = assert!(
    size_of::<Sigset>() == 128
        && offset_of!(Sigset, tail) == 8
        && size_of::<Attr>() == 336
        && align_of::<Attr>() == 8
        && offset_of!(Attr, defaults) == 8
        && offset_of!(Attr, mask) == 136
        && offset_of!(Attr, function) == 272
);

unsafe extern "C" {
    fn __velc_abort_fork_gate(before: bool);
    fn __velc_clone_raw(
        func: extern "C" fn(*mut c_void) -> i32,
        stack: *mut c_void,
        flags: i32,
        arg: *mut c_void,
        parent: *mut i32,
        tls: *mut c_void,
        child: *mut i32,
    ) -> isize;
}
verus! {
const RESETIDS: i32 = 1;
const SETPGROUP: i32 = 2;
const SETSIGDEF: i32 = 4;
const SETSIGMASK: i32 = 8;
const SETSID: i32 = 128;
pub const CLOSE: u32 = 1;
pub const DUP: u32 = 2;
pub const OPEN: u32 = 3;
pub const CHDIR: u32 = 4;
pub const FCHDIR: u32 = 5;
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn flags_valid(flags:i16)->(ok:bool)
 ensures ok==(0<=flags<=255)
{flags>=0 && flags<=255}

#[inline(always)]
fn wants(flags:i32,request:i32)->(yes:bool)
 ensures yes==(flags&request!=0)
{flags&request!=0}

#[inline(always)]
fn valid_fd(fd:i32)->(ok:bool)
 ensures ok==(fd>=0)
{fd>=0}

#[inline(always)]
fn allocation(header:usize,pathbytes:usize)->(size:Option<usize>)
 ensures size.is_some() == (header as int+pathbytes as int<=isize::MAX as int),
 size.is_some() ==> size.unwrap() as int==header as int+pathbytes as int
{if header<=isize::MAX as usize && pathbytes<=isize::MAX as usize-header {Some(header+pathbytes)}else{None}}

#[inline(always)]
fn err(raw:usize)->(r:i32)
 ensures if raw>=usize::MAX-4094 {1<=r<=4095 && raw as int+r as int==usize::MAX as int+1}else{r==0}
{if raw>=usize::MAX-4094 {(usize::MAX-raw+1) as i32}else{0}}

#[inline(always)]
fn preserve_pipe(target:i32,pipe:i32)->(needed:bool)
 ensures needed==(target==pipe)
{target==pipe}

#[inline(always)]
fn dup_kind(source:i32,target:i32,pipe:i32)->(kind:u8)
 ensures kind==if source==pipe {0u8}else if source==target {1u8}else{2u8}
{if source==pipe {0}else if source==target {1}else{2}}

#[inline(always)]
fn inherit_flags(input:usize)->(v:usize)
 ensures v&1==0, v&!1usize==input&!1usize
{
 let v=input & !1usize;
 assert((input & !1usize)&1==0) by(bit_vector);
 assert((input & !1usize)&!1usize==input & !1usize) by(bit_vector);
 v
}

#[inline(always)]
fn set_has(mask:u64,signal:u32)->(selected:bool)
 requires 1<=signal<=64
 ensures selected==(mask & (1u64 << (signal-1) as u32)!=0)
{ mask & (1u64 << (signal-1))!=0 }

/// A mask that the program asks for goes to the child as it is. The caller's
/// own mask loses the signals of the library, which it may only hold for now.
#[inline(always)]
fn mask_value(requested:bool,old:u64,new:u64)->(r:u64)
 ensures requested ==> r==new, !requested ==> r==old&!0x380000000u64
{if requested {new}else{old & !0x380000000u64}}

/// A closed pipe means that the new program runs; a word is the child's error.
#[inline(always)]
fn read_result(n:usize,message:i32)->(e:i32)
 ensures e==if n==4 {message}else{0i32}
{if n==4 {message}else{0}}
}

verus! {
/// # Safety
/// The caller lends a writable, possibly uninitialized native object.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_init(a: *mut Attr, Tracked(p): Tracked<&mut PointsTo<Attr>>) -> (r: i32)
    requires old(p).ptr() == a,
    ensures r == 0, final(p).ptr() == a, final(p).is_init(),
        final(p).value().flags == 0, final(p).value().pgroup == 0,
        final(p).value().priority == 0, final(p).value().policy == 0, final(p).value().function == 0,
        final(p).value().defaults.low == 0, final(p).value().mask.low == 0,
        forall|i: int| 0 <= i < 15 ==> #[trigger] final(p).value().defaults.tail[i].as_option() == Some(0),
        forall|i: int| 0 <= i < 15 ==> #[trigger] final(p).value().mask.tail[i].as_option() == Some(0),
        forall|i: int| 0 <= i < 56 ==> #[trigger] final(p).value().rest[i] == 0,
{
    let empty = Sigset { low: 0, tail: [MaybeUninit::new(0); 15] };
    ptr_mut_write(a, Tracked(p), Attr {
        flags: 0, pgroup: 0, defaults: empty, mask: empty,
        priority: 0, policy: 0, function: 0, rest: [0; 56],
    });
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn posix_spawnattr_destroy(_a: *mut Attr) -> (r: i32)
    ensures r == 0,
{ 0 }

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn posix_spawnattr_setflags(a: &mut Attr, f: i16) -> (r: i32)
    ensures if 0 <= f <= 255 {
        r == 0 && *final(a) == (Attr { flags: f as i32, ..*old(a) })
    } else { r == 22 && *final(a) == *old(a) },
{
    if !flags_valid(f) { return 22; }
    a.flags = f as i32;
    0
}

/// # Safety
/// The caller lends a writable output separate from the live attribute.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_getflags(a: &Attr, out: *mut i16, Tracked(p): Tracked<&mut PointsTo<i16>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.flags as i16,
{
    ptr_mut_write(out, Tracked(p), a.flags as i16);
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn posix_spawnattr_setsigdefault(a: &mut Attr, input: &Sigset) -> (r: i32)
    ensures r == 0, *final(a) == (Attr { defaults: *input, ..*old(a) }),
{
    a.defaults = *input;
    0
}

/// # Safety
/// The caller lends a writable signal set separate from the live attribute.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_getsigdefault(a: &Attr, out: *mut Sigset, Tracked(p): Tracked<&mut PointsTo<Sigset>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.defaults,
{
    ptr_mut_write(out, Tracked(p), a.defaults);
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn posix_spawnattr_setsigmask(a: &mut Attr, input: &Sigset) -> (r: i32)
    ensures r == 0, *final(a) == (Attr { mask: *input, ..*old(a) }),
{
    a.mask = *input;
    0
}

/// # Safety
/// The caller lends a writable signal set separate from the live attribute.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_getsigmask(a: &Attr, out: *mut Sigset, Tracked(p): Tracked<&mut PointsTo<Sigset>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.mask,
{
    ptr_mut_write(out, Tracked(p), a.mask);
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn posix_spawnattr_setpgroup(a: &mut Attr, g: i32) -> (r: i32)
    ensures r == 0, *final(a) == (Attr { pgroup: g, ..*old(a) }),
{
    a.pgroup = g;
    0
}

/// # Safety
/// The caller lends a writable output separate from the live attribute.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawnattr_getpgroup(a: &Attr, out: *mut i32, Tracked(p): Tracked<&mut PointsTo<i32>>) -> (r: i32)
    requires old(p).ptr() == out,
    ensures r == 0, final(p).ptr() == out, final(p).is_init(), final(p).value() == a.pgroup,
{
    ptr_mut_write(out, Tracked(p), a.pgroup);
    0
}

pub const SCHED_ATTR_ENOSYS: i32 = 38;

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.posix_spawnattr_getschedparam")]
pub extern "C" fn posix_spawnattr_getschedparam(_a: *const Attr, _out: *mut u8) -> (r: i32)
    ensures r == SCHED_ATTR_ENOSYS,
    opens_invariants none
    no_unwind
{ SCHED_ATTR_ENOSYS }

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.posix_spawnattr_setschedparam")]
pub extern "C" fn posix_spawnattr_setschedparam(_a: *mut Attr, _out: *const u8) -> (r: i32)
    ensures r == SCHED_ATTR_ENOSYS,
    opens_invariants none
    no_unwind
{ SCHED_ATTR_ENOSYS }

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.posix_spawnattr_getschedpolicy")]
pub extern "C" fn posix_spawnattr_getschedpolicy(_a: *const Attr, _out: *mut i32) -> (r: i32)
    ensures r == SCHED_ATTR_ENOSYS,
    opens_invariants none
    no_unwind
{ SCHED_ATTR_ENOSYS }

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn posix_spawnattr_setschedpolicy(_a: *mut Attr, _out: i32) -> (r: i32)
    ensures r == SCHED_ATTR_ENOSYS,
    opens_invariants none
    no_unwind
{ SCHED_ATTR_ENOSYS }

/// # Safety
/// The caller lends the head field of a writable native action list.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn posix_spawn_file_actions_init(
    a: *mut Actions, Tracked(slot): Tracked<&mut caller::Cells<*mut Action>>,
) -> (r: i32)
    requires actions::seated(a), old(slot).map.dom() == set![0int], old(slot).map[0].ptr() == actions::head_of(a),
    ensures r == 0, final(slot).map.dom() == set![0int], final(slot).map[0].ptr() == actions::head_of(a),
        final(slot).map[0].is_init(), final(slot).map[0].value() == ptr::null_mut::<Action>(),
{
    actions::init(a, Tracked(slot));
    0
}
}
#[unsafe(no_mangle)]
/// # Safety
/// The destination contains a live owned action list. Caller excludes concurrent access.
pub unsafe extern "C" fn posix_spawn_file_actions_destroy(a: *mut Actions) -> i32 {
    // SAFETY: the contract.
    unsafe { actions::destroy(a) };
    0
}

const NOTHING: Order = Order {
    kind: 0,
    fd: -1,
    source: 0,
    flags: 0,
    mode: 0,
};
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list.
pub unsafe extern "C" fn posix_spawn_file_actions_addclose(a: *mut Actions, fd: i32) -> i32 {
    if !valid_fd(fd) {
        return 9;
    }
    let order = Order {
        kind: CLOSE,
        fd,
        ..NOTHING
    };
    // SAFETY: the contract.
    unsafe { actions::add(a, order, None) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list.
pub unsafe extern "C" fn posix_spawn_file_actions_adddup2(a: *mut Actions, s: i32, d: i32) -> i32 {
    if !valid_fd(s) || !valid_fd(d) {
        return 9;
    }
    let order = Order {
        kind: DUP,
        fd: d,
        source: s,
        ..NOTHING
    };
    // SAFETY: the contract.
    unsafe { actions::add(a, order, None) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list; path is not null and names a readable C string.
pub unsafe extern "C" fn posix_spawn_file_actions_addopen(
    a: *mut Actions,
    fd: i32,
    path: *const c_char,
    flags: i32,
    mode: u32,
) -> i32 {
    if !valid_fd(fd) {
        return 9;
    }
    let order = Order {
        kind: OPEN,
        fd,
        flags,
        mode,
        ..NOTHING
    };
    // SAFETY: the contract.
    unsafe { actions::add(a, order, Some(caller::measured(path.cast()))) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list; path is not null and names a readable C string.
pub unsafe extern "C" fn posix_spawn_file_actions_addchdir_np(
    a: *mut Actions,
    path: *const c_char,
) -> i32 {
    let order = Order {
        kind: CHDIR,
        ..NOTHING
    };
    // SAFETY: the contract.
    unsafe { actions::add(a, order, Some(caller::measured(path.cast()))) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list.
pub unsafe extern "C" fn posix_spawn_file_actions_addfchdir_np(a: *mut Actions, fd: i32) -> i32 {
    if !valid_fd(fd) {
        return 9;
    }
    let order = Order {
        kind: FCHDIR,
        fd,
        ..NOTHING
    };
    // SAFETY: the contract.
    unsafe { actions::add(a, order, None) }
}

/// # Safety
/// The arguments are what the call `n` asks for.
#[inline]
unsafe fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let r;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")n=>r,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,
        lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            r = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                0,
                0,
            ) as _;
        }
    }
    r
}
/// # Safety
/// Each address is zero or one of a word, and `prev` may be written.
#[inline]
unsafe fn sigmask(how: usize, set: *const u64, prev: *mut u64) -> i32 {
    // SAFETY: the contract.
    err(unsafe { raw(14, how, set as usize, prev as usize, 8) })
}
fn child_fail(pipe: i32, e: i32) -> ! {
    let addr = &raw const e as usize;
    loop {
        // SAFETY: a word of this frame.
        let r = unsafe { raw(1, pipe as usize, addr, size_of::<i32>(), 0) };
        if err(r) != 4 {
            break;
        }
    }
    // SAFETY: the end of the child.
    let _ = unsafe { raw(60, 127, 0, 0, 0) };
    loop {
        core::hint::spin_loop();
    }
}

/// Everything that the child needs; the parent waits until the child is done.
struct Start {
    program: Program,
    actions: *const Actions,
    wishes: Wishes,
    pipe: [i32; 2],
}
extern "C" fn start(arg: *mut c_void) -> i32 {
    // SAFETY: `spawn` passes its live, no longer changing Start object. The caller of
    // posix_spawn gave its strings and its list of actions, or null.
    let (e, pipe) = unsafe {
        let s = &*arg.cast::<Start>();
        let actions = if s.actions.is_null() {
            None
        } else {
            Some(Walk::new(s.actions))
        };
        child::run(&s.program, &s.wishes, actions, s.pipe)
    };
    child_fail(pipe, e)
}
/// Room for a complete path in __execvpe and for the frames above it.
#[repr(C, align(16))]
struct Stack([MaybeUninit<u8>; 5632]);
const VM_VFORK_SIGCHLD: i32 = 0x100 | 0x4000 | 17;

/// # Safety
/// As for `posix_spawn`.
unsafe fn spawn(
    out: *mut i32,
    program: Program,
    actions: *const Actions,
    attr: Option<&Attr>,
) -> i32 {
    let mut old = 0u64;
    let all = u64::MAX;
    // SAFETY: two words of this frame.
    let e = unsafe { sigmask(0, &raw const all, &raw mut old) };
    if e != 0 {
        return e;
    }
    // The lock keeps the action of SIGABRT stable while the child copies it,
    // and keeps the pipe from leaking into a concurrent fork without exec.
    // SAFETY: every signal is blocked until the release below.
    unsafe { __velc_abort_fork_gate(true) };
    let mut fds = [0i32; 2];
    // SAFETY: the array has room for two descriptors.
    let e = err(unsafe { raw(293, (&raw mut fds) as usize, 0x80000, 0, 0) });
    if e != 0 {
        // SAFETY: the gate was closed above.
        unsafe { __velc_abort_fork_gate(false) };
        errno::set_errno(e);
        // SAFETY: a word of this frame.
        let _ = unsafe { sigmask(2, &raw const old, ptr::null_mut()) };
        return e;
    }
    let mut start_info = Start {
        program,
        actions,
        wishes: Wishes {
            flags: attr.map_or(0, |a| a.flags),
            pgroup: attr.map_or(0, |a| a.pgroup),
            defaults: attr.map_or(0, |a| a.defaults.low),
            mask: attr.map_or(0, |a| a.mask.low),
            old,
        },
        pipe: fds,
    };
    let mut stack = MaybeUninit::<Stack>::uninit();
    // SAFETY: CLONE_VFORK suspends this thread, and with it both objects, until
    // the child has left this memory by exec or exit.
    let result = unsafe {
        __velc_clone_raw(
            start,
            stack.as_mut_ptr().add(1).cast(),
            VM_VFORK_SIGCHLD,
            (&raw mut start_info).cast(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        )
    } as usize;
    close(fds[1]);
    // SAFETY: the gate was closed above.
    unsafe { __velc_abort_fork_gate(false) };
    let mut e = err(result);
    if e == 0 {
        let mut msg = 0i32;
        // SAFETY: a word of this frame.
        let n = unsafe {
            raw(
                0,
                fds[0] as usize,
                &raw mut msg as usize,
                size_of::<i32>(),
                0,
            )
        };
        e = read_result(n, msg);
        if n == size_of::<i32>() {
            // SAFETY: no address is passed.
            let _ = unsafe { raw(61, result, 0, 0, 0) };
        }
    }
    close(fds[0]);
    // SAFETY: a word of this frame.
    let _ = unsafe { sigmask(2, &raw const old, ptr::null_mut()) };
    if e == 0 && !out.is_null() {
        // SAFETY: the output of the C caller.
        unsafe { out.write(result as i32) };
    }
    e
}
#[unsafe(no_mangle)]
/// # Safety
/// Valid immutable actions, attributes, C path and vectors; optional output is writable.
pub unsafe extern "C" fn posix_spawn(
    out: *mut i32,
    file: *const c_char,
    actions: *const Actions,
    attr: *const Attr,
    argv: Strings,
    env: Strings,
) -> i32 {
    let search = false;
    let program = Program {
        file,
        search,
        argv,
        env,
    };
    // SAFETY: the contract.
    unsafe { spawn(out, program, actions, attr.as_ref()) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Valid immutable actions, attributes, C filename and vectors; optional output is writable.
/// Process environment must remain stable through the call.
pub unsafe extern "C" fn posix_spawnp(
    out: *mut i32,
    file: *const c_char,
    actions: *const Actions,
    attr: *const Attr,
    argv: Strings,
    env: Strings,
) -> i32 {
    let search = true;
    let program = Program {
        file,
        search,
        argv,
        env,
    };
    // SAFETY: the contract.
    unsafe { spawn(out, program, actions, attr.as_ref()) }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/spawn.rs"]
mod bounded;
