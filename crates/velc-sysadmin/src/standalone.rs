#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Direct Linux administration calls. The kernel owns privilege checks,
//! pointer validation and partial effects; nothing is emulated here.
use core::ffi::{c_char, c_void};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::{error, publish, raw, set_errno, word};

#[repr(C)]
pub struct Pair {
    sec: i64,
    sub: i64,
}
unsafe extern "C" {
    fn clock_settime(id: i32, time: *const Pair) -> i32;
    fn getauxval(kind: usize) -> usize;
    fn __velc_self() -> *mut u8;
}
core::arch::global_asm!(".hidden __velc_self");

/// Offsets inside the native thread record, asserted by velc-thread.
const TID: usize = 48;
const SIGNAL_LOCK: usize = 176;

verus! {
#[derive(Clone, Copy)]
enum Op {
    Ptrace, Syslog, SetFsUid, SetFsGid, CapSet, Vhangup, PivotRoot, Acct,
    Mount, Umount, SwapOn, SwapOff, Reboot, HostName, DomainName, InitModule,
    DeleteModule, QuotaCtl, SetAffinity, Unshare, FanInit, FanMark,
    NameToHandle, OpenByHandle, SetNs, ReadV, WriteV,
}

/// Logical (x86_64) operation numbers.
#[inline(always)]
fn number(op: Op) -> (r: usize)
    ensures r == match op {
        Op::Ptrace => 101usize, Op::Syslog => 103usize, Op::SetFsUid => 122usize,
        Op::SetFsGid => 123usize, Op::CapSet => 126usize, Op::Vhangup => 153usize,
        Op::PivotRoot => 155usize, Op::Acct => 163usize, Op::Mount => 165usize,
        Op::Umount => 166usize, Op::SwapOn => 167usize, Op::SwapOff => 168usize,
        Op::Reboot => 169usize, Op::HostName => 170usize, Op::DomainName => 171usize,
        Op::InitModule => 175usize, Op::DeleteModule => 176usize, Op::QuotaCtl => 179usize,
        Op::SetAffinity => 203usize, Op::Unshare => 272usize, Op::FanInit => 300usize,
        Op::FanMark => 301usize, Op::NameToHandle => 303usize, Op::OpenByHandle => 304usize,
        Op::SetNs => 308usize, Op::ReadV => 310usize, Op::WriteV => 311usize,
    },
{
    match op {
        Op::Ptrace => 101, Op::Syslog => 103, Op::SetFsUid => 122, Op::SetFsGid => 123,
        Op::CapSet => 126, Op::Vhangup => 153, Op::PivotRoot => 155, Op::Acct => 163,
        Op::Mount => 165, Op::Umount => 166, Op::SwapOn => 167, Op::SwapOff => 168,
        Op::Reboot => 169, Op::HostName => 170, Op::DomainName => 171,
        Op::InitModule => 175, Op::DeleteModule => 176, Op::QuotaCtl => 179,
        Op::SetAffinity => 203, Op::Unshare => 272, Op::FanInit => 300, Op::FanMark => 301,
        Op::NameToHandle => 303, Op::OpenByHandle => 304, Op::SetNs => 308,
        Op::ReadV => 310, Op::WriteV => 311,
    }
}

/// Nanoseconds of a valid microsecond field; the reference compares it as an
/// unsigned value, so a negative field is rejected as well.
#[inline(always)]
fn micro_to_nano(usec: i64) -> (r: Option<i64>)
    ensures
        r.is_some() == (0 <= usec < 1_000_000),
        r.is_some() ==> r.unwrap() as int == usec as int * 1000,
{
    if !(0..1_000_000).contains(&usec) { None } else { Some(usec * 1000) }
}

/// PTRACE_PEEK{TEXT,DATA,USER} (1..=3) return the word through memory.
#[inline(always)]
fn peeks(request: i32) -> (r: bool)
    ensures r == (1 <= request <= 3),
{
    (1..=3).contains(&request)
}
}

macro_rules! direct {
    ($($name:ident = $op:ident -> $out:ty, ($($arg:ident: $ty:ty),*), [$($w:expr),*];)*) => {$(
        /// # Safety
        /// Pointer arguments must satisfy the Linux contract of this call.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name($($arg: $ty),*) -> $out {
            let given: &[usize] = &[$($w),*];
            let mut words = [0usize; 6];
            words[..given.len()].copy_from_slice(given);
            // SAFETY: the caller satisfies the operation's contract.
            publish(unsafe { raw(number(Op::$op), words) }) as $out
        }
    )*};
}
// Port permissions exist on x86 only; the reference exports neither function
// on AArch64.
#[cfg(target_arch = "x86_64")]
/// # Safety
/// The caller owns the consequences of direct port access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ioperm(from: usize, count: usize, on: i32) -> i32 {
    // SAFETY: no memory arguments.
    publish(unsafe { raw(173, [from, count, word(on), 0, 0, 0]) }) as i32
}
#[cfg(target_arch = "x86_64")]
/// # Safety
/// The caller owns the consequences of direct port access.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn iopl(level: i32) -> i32 {
    // SAFETY: no memory arguments.
    publish(unsafe { raw(172, [word(level), 0, 0, 0, 0, 0]) }) as i32
}
direct! {
    acct = Acct -> i32, (path: *const c_char), [path.expose_provenance()];
    capset = CapSet -> i32, (head: *mut c_void, data: *mut c_void), [head.expose_provenance(), data.expose_provenance()];
    delete_module = DeleteModule -> i32, (name: *const c_char, flags: u32),
        [name.expose_provenance(), flags as usize];
    init_module = InitModule -> i32, (image: *mut c_void, len: usize, args: *const c_char),
        [image.expose_provenance(), len, args.expose_provenance()];
    fanotify_init = FanInit -> i32, (flags: u32, event: u32), [flags as usize, event as usize];
    fanotify_mark = FanMark -> i32,
        (fd: i32, flags: u32, mask: u64, dir: i32, path: *const c_char),
        [word(fd), flags as usize, mask as usize, word(dir), path.expose_provenance()];
    klogctl = Syslog -> i32, (kind: i32, buf: *mut c_char, len: i32),
        [word(kind), buf.expose_provenance(), word(len)];
    mount = Mount -> i32, (source: *const c_char, dir: *const c_char, kind: *const c_char,
        flags: usize, data: *const c_void),
        [source.expose_provenance(), dir.expose_provenance(), kind.expose_provenance(), flags, data.expose_provenance()];
    umount = Umount -> i32, (dir: *const c_char), [dir.expose_provenance()];
    umount2 = Umount -> i32, (dir: *const c_char, flags: i32), [dir.expose_provenance(), word(flags)];
    name_to_handle_at = NameToHandle -> i32, (dir: i32, path: *const c_char,
        handle: *mut c_void, id: *mut i32, flags: i32),
        [word(dir), path.expose_provenance(), handle.expose_provenance(), id.expose_provenance(), word(flags)];
    open_by_handle_at = OpenByHandle -> i32, (fd: i32, handle: *mut c_void, flags: i32),
        [word(fd), handle.expose_provenance(), word(flags)];
    pivot_root = PivotRoot -> i32, (new: *const c_char, old: *const c_char),
        [new.expose_provenance(), old.expose_provenance()];
    process_vm_readv = ReadV -> isize, (pid: i32, local: *const c_void, nl: usize,
        remote: *const c_void, nr: usize, flags: usize),
        [word(pid), local.expose_provenance(), nl, remote.expose_provenance(), nr, flags];
    process_vm_writev = WriteV -> isize, (pid: i32, local: *const c_void, nl: usize,
        remote: *const c_void, nr: usize, flags: usize),
        [word(pid), local.expose_provenance(), nl, remote.expose_provenance(), nr, flags];
    quotactl = QuotaCtl -> i32, (cmd: i32, special: *const c_char, id: i32, addr: *mut c_char),
        [word(cmd), special.expose_provenance(), word(id), addr.expose_provenance()];
    reboot = Reboot -> i32, (kind: i32), [0xfee1_dead, 672_274_793, word(kind)];
    setdomainname = DomainName -> i32, (name: *const c_char, len: usize), [name.expose_provenance(), len];
    sethostname = HostName -> i32, (name: *const c_char, len: usize), [name.expose_provenance(), len];
    setfsgid = SetFsGid -> i32, (gid: u32), [gid as usize];
    setfsuid = SetFsUid -> i32, (uid: u32), [uid as usize];
    setns = SetNs -> i32, (fd: i32, kind: i32), [word(fd), word(kind)];
    swapoff = SwapOff -> i32, (path: *const c_char), [path.expose_provenance()];
    swapon = SwapOn -> i32, (path: *const c_char, flags: i32), [path.expose_provenance(), word(flags)];
    unshare = Unshare -> i32, (flags: i32), [word(flags)];
    vhangup = Vhangup -> i32, (), [];
}

/// The C prototype is variadic after `request`. Integer variadic arguments use
/// the same registers as named ones in both supported ABIs, and an argument
/// the caller omitted is only forwarded as a machine word.
///
/// # Safety
/// The arguments must satisfy the contract of the selected ptrace request.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptrace(request: i32, pid: i32, addr: usize, data: usize) -> i64 {
    let mut value = 0i64;
    let peek = peeks(request);
    let data = if peek {
        (&raw mut value).expose_provenance()
    } else {
        data
    };
    // SAFETY: a peek writes one word to `value`; the rest is the caller's.
    let r = publish(unsafe {
        raw(
            number(Op::Ptrace),
            [word(request), word(pid), addr, data, 0, 0],
        )
    });
    if r < 0 || !peek { r as i64 } else { value }
}

/// # Safety
/// `time` is null or a readable timeval. The time zone is ignored.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn settimeofday(time: *const Pair, _zone: *const c_void) -> i32 {
    if time.is_null() {
        return 0;
    }
    // SAFETY: nonnull input is a readable timeval.
    let Some(nsec) = micro_to_nano(unsafe { (*time).sub }) else {
        set_errno(22);
        return -1;
    };
    // SAFETY: the timespec lives for the whole call.
    unsafe {
        clock_settime(
            0,
            &Pair {
                sec: (*time).sec,
                sub: nsec,
            },
        )
    }
}

/// # Safety
/// `seconds` points to a readable time_t.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stime(seconds: *const i64) -> i32 {
    // SAFETY: the caller supplies one readable word.
    let time = Pair {
        sec: unsafe { seconds.read() },
        sub: 0,
    };
    // SAFETY: the local value is live for the call.
    unsafe { settimeofday(&time, core::ptr::null()) }
}

/// The reference caches this decision at startup from the same constant
/// auxiliary vector: AT_SECURE, or a real/effective ID mismatch.
#[unsafe(no_mangle)]
pub extern "C" fn issetugid() -> i32 {
    let saved = gate::errno();
    // SAFETY: getauxval has no pointer arguments.
    let v = |kind| unsafe { getauxval(kind) };
    let secure = v(23) != 0 || v(11) != v(12) || v(13) != v(14);
    set_errno(saved);
    i32::from(secure)
}

/// # Safety
/// `target` is a live pthread handle; `set` is readable for `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setaffinity_np(
    target: *mut u8,
    size: usize,
    set: *const c_void,
) -> i32 {
    use core::sync::atomic::{AtomicI32, Ordering};
    // SAFETY: the kernel validates the mask; the ID names a live task.
    let apply = |tid: i32| {
        error(unsafe {
            raw(
                number(Op::SetAffinity),
                [word(tid), size, set.expose_provenance(), 0, 0, 0],
            )
        })
    };
    // SAFETY: a live handle keeps its record; the exit path clears the ID
    // under the same lock with every signal blocked.
    unsafe {
        if target == __velc_self() {
            return apply(0);
        }
        let old = gate::block(u64::MAX);
        let lock = Lock::from_word(&*target.add(SIGNAL_LOCK).cast::<AtomicI32>());
        lock.acquire();
        let tid = (*target.add(TID).cast::<AtomicI32>()).load(Ordering::Acquire);
        let status = if tid > 0 { apply(tid) } else { 3 };
        lock.release();
        gate::restore(old);
        status
    }
}

#[path = "../../velc-lock/src/lib.rs"]
mod sleeping;
use sleeping::Lock;

#[cfg(kani)]
#[path = "../../../verification/bounded/sysadmin.rs"]
mod bounded;
