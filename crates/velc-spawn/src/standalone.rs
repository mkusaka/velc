#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    ffi::{c_char, c_void},
    mem::{MaybeUninit, align_of, offset_of, size_of},
    ptr,
    sync::atomic::{AtomicU64, Ordering},
};
use vstd::prelude::*;

type Strings = *const *const c_char;
type Sigset = [u64; 16];
#[repr(C)]
pub struct Attr {
    flags: i32,
    pgroup: i32,
    defaults: Sigset,
    mask: Sigset,
    priority: i32,
    policy: i32,
    function: usize,
    rest: [u8; 56],
}
#[repr(C)]
pub struct Actions {
    opaque0: [MaybeUninit<i32>; 2],
    head: *mut Action,
    opaque: [MaybeUninit<i32>; 16],
}
#[repr(C)]
struct Action {
    next: *mut Action,
    prev: *mut Action,
    kind: u32,
    fd: i32,
    source: i32,
    flags: i32,
    mode: u32,
}
#[repr(C)]
struct KernelSigaction {
    handler: usize,
    flags: usize,
    restorer: usize,
    mask: u64,
}
const _: () = assert!(
    size_of::<Attr>() == 336
        && align_of::<Attr>() == 8
        && offset_of!(Attr, defaults) == 8
        && offset_of!(Attr, mask) == 136
        && offset_of!(Attr, function) == 272
        && size_of::<Actions>() == 80
        && align_of::<Actions>() == 8
        && offset_of!(Actions, head) == 8
);

unsafe extern "C" {
    static __velc_handled_signals: AtomicU64;
    // Its own memory, as in musl: a malloc of the program may call this unit.
    #[link_name = "__velc_malloc"]
    fn malloc(n: usize) -> *mut c_void;
    #[link_name = "__velc_free"]
    fn free(p: *mut c_void);
    fn __execvpe(p: *const c_char, argv: Strings, env: Strings) -> i32;
    fn __errno_location() -> *mut i32;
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
core::arch::global_asm!(".hidden __velc_malloc, __velc_free");
const RESETIDS: i32 = 1;
const SETPGROUP: i32 = 2;
const SETSIGDEF: i32 = 4;
const SETSIGMASK: i32 = 8;
const SETSID: i32 = 128;
const CLOSE: u32 = 1;
const DUP: u32 = 2;
const OPEN: u32 = 3;
const CHDIR: u32 = 4;
const FCHDIR: u32 = 5;

verus! {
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

#[unsafe(no_mangle)]
/// # Safety
/// The destination is a writable native spawn attribute object.
pub unsafe extern "C" fn posix_spawnattr_init(a: *mut Attr) -> i32 {
    unsafe {
        a.write(Attr {
            flags: 0,
            pgroup: 0,
            defaults: [0; 16],
            mask: [0; 16],
            priority: 0,
            policy: 0,
            function: 0,
            rest: [0; 56],
        });
    }
    0
}
#[unsafe(no_mangle)]
pub extern "C" fn posix_spawnattr_destroy(_a: *mut Attr) -> i32 {
    0
}

#[unsafe(no_mangle)]
/// # Safety
/// The destination is a live writable native object.
pub unsafe extern "C" fn posix_spawnattr_setflags(a: *mut Attr, f: i16) -> i32 {
    if !flags_valid(f) {
        return 22;
    }
    unsafe { (*a).flags = f as i32 };
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// Both operands have valid native layouts; output is writable.
pub unsafe extern "C" fn posix_spawnattr_getflags(a: *const Attr, f: *mut i16) -> i32 {
    unsafe { f.write((*a).flags as i16) };
    0
}
macro_rules! attr_field {
    ($get:ident,$set:ident,$field:ident,$ty:ty) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nBoth operands must be valid native objects; output is writable."]
        pub unsafe extern "C" fn $get(a: *const Attr, out: *mut $ty) -> i32 {
            unsafe { out.write((*a).$field) };
            0
        }
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nBoth operands must be valid native objects; attribute is writable."]
        pub unsafe extern "C" fn $set(a: *mut Attr, input: *const $ty) -> i32 {
            unsafe { (*a).$field = input.read() };
            0
        }
    };
}
attr_field!(
    posix_spawnattr_getsigdefault,
    posix_spawnattr_setsigdefault,
    defaults,
    Sigset
);
attr_field!(
    posix_spawnattr_getsigmask,
    posix_spawnattr_setsigmask,
    mask,
    Sigset
);
#[unsafe(no_mangle)]
/// # Safety
/// The attribute object is writable.
pub unsafe extern "C" fn posix_spawnattr_setpgroup(a: *mut Attr, g: i32) -> i32 {
    unsafe { (*a).pgroup = g };
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// Both objects are valid; output is writable.
pub unsafe extern "C" fn posix_spawnattr_getpgroup(a: *const Attr, out: *mut i32) -> i32 {
    unsafe { out.write((*a).pgroup) };
    0
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.posix_spawnattr_getschedparam")]
pub extern "C" fn posix_spawnattr_getschedparam(_a: *const Attr, _out: *mut c_void) -> i32 {
    38
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.posix_spawnattr_setschedparam")]
pub extern "C" fn posix_spawnattr_setschedparam(_a: *mut Attr, _out: *const c_void) -> i32 {
    38
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.posix_spawnattr_getschedpolicy")]
pub extern "C" fn posix_spawnattr_getschedpolicy(_a: *const Attr, _out: *mut i32) -> i32 {
    38
}
#[unsafe(no_mangle)]
pub extern "C" fn posix_spawnattr_setschedpolicy(_a: *mut Attr, _out: i32) -> i32 {
    38
}

#[unsafe(no_mangle)]
/// # Safety
/// The destination is a writable native action list.
pub unsafe extern "C" fn posix_spawn_file_actions_init(a: *mut Actions) -> i32 {
    unsafe { (&raw mut (*a).head).write(ptr::null_mut()) };
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// The destination contains a live owned action list. Caller excludes concurrent access.
pub unsafe extern "C" fn posix_spawn_file_actions_destroy(a: *mut Actions) -> i32 {
    let mut head = unsafe { (*a).head };
    while !head.is_null() {
        let next = unsafe { (*head).next };
        unsafe { free(head.cast()) };
        head = next;
    }
    0
}

unsafe fn add(
    a: *mut Actions,
    kind: u32,
    fd: i32,
    source: i32,
    flags: i32,
    mode: u32,
    path: *const c_char,
) -> i32 {
    let mut n = 0usize;
    if !path.is_null() {
        // Valid C string provides a readable NUL and extent no longer than isize::MAX.
        while unsafe { path.add(n).read() } != 0 {
            n += 1;
        }
        n += 1;
    }
    let Some(bytes) = allocation(size_of::<Action>(), n) else {
        return 12;
    };
    let node = unsafe { malloc(bytes) }.cast::<Action>();
    if node.is_null() {
        return 12;
    }
    unsafe {
        let last = (*a).head;
        node.write(Action {
            next: last,
            prev: ptr::null_mut(),
            kind,
            fd,
            source,
            flags,
            mode,
        });
        if n != 0 {
            ptr::copy_nonoverlapping(path, node.add(1).cast(), n);
        }
        if !last.is_null() {
            (*last).prev = node;
        }
        (*a).head = node;
    }
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list.
pub unsafe extern "C" fn posix_spawn_file_actions_addclose(a: *mut Actions, fd: i32) -> i32 {
    if !valid_fd(fd) {
        return 9;
    }
    unsafe { add(a, CLOSE, fd, 0, 0, 0, ptr::null()) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list.
pub unsafe extern "C" fn posix_spawn_file_actions_adddup2(a: *mut Actions, s: i32, d: i32) -> i32 {
    if !valid_fd(s) || !valid_fd(d) {
        return 9;
    }
    unsafe { add(a, DUP, d, s, 0, 0, ptr::null()) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list; path names a readable C string.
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
    unsafe { add(a, OPEN, fd, 0, flags, mode, path) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list; path names a readable C string.
pub unsafe extern "C" fn posix_spawn_file_actions_addchdir_np(
    a: *mut Actions,
    path: *const c_char,
) -> i32 {
    unsafe { add(a, CHDIR, -1, 0, 0, 0, path) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized writable native action list.
pub unsafe extern "C" fn posix_spawn_file_actions_addfchdir_np(a: *mut Actions, fd: i32) -> i32 {
    if !valid_fd(fd) {
        return 9;
    }
    unsafe { add(a, FCHDIR, fd, 0, 0, 0, ptr::null()) }
}

#[inline]
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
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
#[inline]
fn close(fd: i32) {
    let _ = raw(3, fd as usize, 0, 0, 0);
}
#[inline]
fn sigmask(how: usize, set: *const u64, prev: *mut u64) -> i32 {
    err(raw(14, how, set as usize, prev as usize, 8))
}
fn sig_defaults(flags: i32, defaults: u64) {
    let mut reset = KernelSigaction {
        handler: 0,
        flags: 0,
        restorer: 0,
        mask: 0,
    };
    let mut current = MaybeUninit::<KernelSigaction>::uninit();
    // The library installs handlers for its own three signals by itself.
    // SAFETY: a static of the signal unit.
    let handled = unsafe { &__velc_handled_signals }.load(Ordering::SeqCst) | 7 << 31;
    for sig in 1..=64u32 {
        let force = wants(flags, SETSIGDEF) && set_has(defaults, sig);
        if force {
            reset.handler = 0;
        } else {
            if !set_has(handled, sig) {
                continue;
            }
            if err(raw(13, sig as usize, 0, current.as_mut_ptr() as usize, 8)) != 0 {
                continue;
            }
            let state = unsafe { current.assume_init_ref() };
            if state.handler <= 1 {
                continue;
            }
            reset.handler = usize::from((32..=34).contains(&sig));
        }
        let _ = raw(13, sig as usize, &raw const reset as usize, 0, 8);
    }
}

fn move_pipe(target: i32, write: &mut i32) -> i32 {
    if !preserve_pipe(target, *write) {
        return 0;
    }
    let next = raw(72, *write as usize, 1030, 0, 0); // F_DUPFD_CLOEXEC
    let e = err(next);
    if e != 0 {
        return e;
    }
    close(*write);
    *write = next as i32;
    0
}
fn action_result(node: &Action, path: *const c_char, pipe: i32) -> i32 {
    let dest = node.fd as usize;
    match node.kind {
        CLOSE => {
            close(node.fd);
            0
        }
        DUP => {
            let src = node.source as usize;
            match dup_kind(node.source, node.fd, pipe) {
                0 => 9,
                1 => {
                    let flags = raw(72, src, 1, 0, 0);
                    let e = err(flags);
                    if e != 0 {
                        e
                    } else {
                        err(raw(72, src, 2, inherit_flags(flags), 0))
                    }
                }
                _ => err(raw(33, src, dest, 0, 0)),
            }
        }
        OPEN => {
            let r = raw(
                257,
                (-100isize) as usize,
                path as usize,
                node.flags as usize,
                node.mode as usize,
            );
            let e = err(r);
            if e != 0 {
                return e;
            }
            if r == dest {
                return 0;
            }
            let e = err(raw(33, r, dest, 0, 0));
            close(r as i32);
            e
        }
        CHDIR => err(raw(80, path as usize, 0, 0, 0)),
        FCHDIR => err(raw(81, dest, 0, 0, 0)),
        _ => 22,
    }
}
fn child_fail(pipe: i32, e: i32) -> ! {
    let addr = &raw const e as usize;
    loop {
        let r = raw(1, pipe as usize, addr, size_of::<i32>(), 0);
        if err(r) != 4 {
            break;
        }
    }
    let _ = raw(60, 127, 0, 0, 0);
    loop {
        core::hint::spin_loop();
    }
}

struct Spawn<'a> {
    file: *const c_char,
    actions: *const Actions,
    attr: Option<&'a Attr>,
    argv: Strings,
    env: Strings,
    search: bool,
}
fn child(s: &Spawn<'_>, mask: u64, flags: i32, mut write: i32, read: i32) -> ! {
    close(read);
    let defaults = s.attr.map_or(0, |a| a.defaults[0]);
    sig_defaults(flags, defaults);
    if wants(flags, SETSID) {
        let e = err(raw(112, 0, 0, 0, 0));
        if e != 0 {
            child_fail(write, e);
        }
    }
    if wants(flags, SETPGROUP) {
        let pgroup = s.attr.map_or(0, |a| a.pgroup);
        let e = err(raw(109, 0, pgroup as usize, 0, 0));
        if e != 0 {
            child_fail(write, e);
        }
    }
    if wants(flags, RESETIDS) {
        // Direct calls: the library functions would change every thread of the
        // parent, whose memory this process shares.
        for (get, set) in [(104, 106), (102, 105)] {
            let e = err(raw(set, raw(get, 0, 0, 0, 0), 0, 0, 0));
            if e != 0 {
                child_fail(write, e);
            }
        }
    }
    if !s.actions.is_null() {
        let mut node = unsafe { (*s.actions).head };
        if !node.is_null() {
            while !unsafe { (*node).next }.is_null() {
                node = unsafe { (*node).next };
            }
            while !node.is_null() {
                let action = unsafe { &*node };
                let e = move_pipe(action.fd, &mut write);
                if e != 0 {
                    child_fail(write, e);
                }
                let e = action_result(action, unsafe { node.add(1).cast() }, write);
                if e != 0 {
                    child_fail(write, e);
                }
                node = action.prev;
            }
        }
    }
    let target_mask = mask_value(
        wants(flags, SETSIGMASK),
        mask,
        s.attr.map_or(0, |a| a.mask[0]),
    );
    let e = sigmask(2, &raw const target_mask, ptr::null_mut());
    if e != 0 {
        child_fail(write, e);
    }
    // Like the program's own exec functions, a failure also sets errno. The
    // caller sees that, because the memory is shared.
    let errno = unsafe { __errno_location() };
    if s.search {
        unsafe { __execvpe(s.file, s.argv, s.env) };
    } else {
        let e = err(raw(59, s.file as usize, s.argv as usize, s.env as usize, 0));
        unsafe { errno.write(e) };
    }
    child_fail(write, unsafe { errno.read() });
}

/// Everything that the child needs; the parent waits until the child is done.
struct Start<'a> {
    spawn: &'a Spawn<'a>,
    mask: u64,
    flags: i32,
    pipe: [i32; 2],
}
extern "C" fn start(arg: *mut c_void) -> i32 {
    // SAFETY: `spawn` passes its live, no longer changing Start object.
    let s = unsafe { &*arg.cast::<Start<'_>>() };
    child(s.spawn, s.mask, s.flags, s.pipe[1], s.pipe[0])
}
/// Room for a complete path in __execvpe and for the frames above it.
#[repr(C, align(16))]
struct Stack([MaybeUninit<u8>; 5632]);
const VM_VFORK_SIGCHLD: i32 = 0x100 | 0x4000 | 17;

fn spawn(out: *mut i32, s: Spawn<'_>) -> i32 {
    let mut old = 0u64;
    let all = u64::MAX;
    let e = sigmask(0, &raw const all, &raw mut old);
    if e != 0 {
        return e;
    }
    // The lock keeps the action of SIGABRT stable while the child copies it,
    // and keeps the pipe from leaking into a concurrent fork without exec.
    // SAFETY: every signal is blocked until the release below.
    unsafe { __velc_abort_fork_gate(true) };
    let mut fds = [0i32; 2];
    let e = err(raw(293, (&raw mut fds) as usize, 0x80000, 0, 0));
    if e != 0 {
        unsafe {
            __velc_abort_fork_gate(false);
            __errno_location().write(e);
        }
        let _ = sigmask(2, &raw const old, ptr::null_mut());
        return e;
    }
    let mut start_info = Start {
        flags: s.attr.map_or(0, |a| a.flags),
        spawn: &s,
        mask: old,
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
    unsafe { __velc_abort_fork_gate(false) };
    let mut e = err(result);
    if e == 0 {
        let mut msg = 0i32;
        let n = raw(
            0,
            fds[0] as usize,
            &raw mut msg as usize,
            size_of::<i32>(),
            0,
        );
        e = read_result(n, msg);
        if n == size_of::<i32>() {
            let _ = raw(61, result, 0, 0, 0);
        }
    }
    close(fds[0]);
    let _ = sigmask(2, &raw const old, ptr::null_mut());
    if e == 0 && !out.is_null() {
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
    spawn(
        out,
        Spawn {
            file,
            actions,
            attr: unsafe { attr.as_ref() },
            argv,
            env,
            search: false,
        },
    )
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
    spawn(
        out,
        Spawn {
            file,
            actions,
            attr: unsafe { attr.as_ref() },
            argv,
            env,
            search: true,
        },
    )
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/spawn.rs"]
mod bounded;
