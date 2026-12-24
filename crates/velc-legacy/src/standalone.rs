#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Obsolete process and terminal interfaces: cuserid, daemon, getpass, gets.
use core::{
    ffi::{c_char, c_void},
    ptr,
};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::raw;

#[repr(C)]
struct Account {
    name: *mut c_char,
    password: *mut c_char,
    uid: u32,
    gid: u32,
    gecos: *mut c_char,
    dir: *mut c_char,
    shell: *mut c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
    input: u32,
    output: u32,
    control: u32,
    local: u32,
    line: u8,
    chars: [u8; 32],
    speeds: [u32; 2],
}
const _: () = assert!(size_of::<Account>() == 48 && size_of::<Termios>() == 60);

unsafe extern "C" {
    static stdin: *mut c_void;
    fn getc_unlocked(f: *mut c_void) -> i32;
    fn feof(f: *mut c_void) -> i32;
    fn flockfile(f: *mut c_void);
    fn funlockfile(f: *mut c_void);
    fn getpwuid_r(
        uid: u32,
        out: *mut Account,
        buf: *mut c_char,
        size: usize,
        found: *mut *mut Account,
    ) -> i32;
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    fn close(fd: i32) -> i32;
    fn read(fd: i32, buf: *mut c_void, size: usize) -> isize;
    fn dprintf(fd: i32, format: *const c_char, ...) -> i32;
    fn chdir(path: *const c_char) -> i32;
    fn dup2(from: i32, to: i32) -> i32;
    fn fork() -> i32;
    fn setsid() -> i32;
    fn _exit(status: i32) -> !;
    fn tcgetattr(fd: i32, out: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, when: i32, new: *const Termios) -> i32;
    fn tcdrain(fd: i32) -> i32;
}

const L_CUSERID: usize = 20;
const PASSWORD: usize = 128;

verus! {
/// Terminal modes for reading a secret line: no echo and no signals, line
/// editing on, carriage return read as newline.
fn secret_modes(local: u32, input: u32) -> (r: (u32, u32))
    ensures
        r.0 & 0x9 == 0 && r.0 & 0x2 == 0x2 && r.0 & !0xbu32 == local & !0xbu32,
        r.1 & 0xc0 == 0 && r.1 & 0x100 == 0x100 && r.1 & !0x1c0u32 == input & !0x1c0u32,
{
    let l = (local & !0x9u32) | 0x2;
    let i = (input & !0xc0u32) | 0x100;
    assert(l & 0x9 == 0 && l & 0x2 == 0x2 && l & !0xbu32 == local & !0xbu32) by(bit_vector)
        requires l == (local & !0x9u32) | 0x2;
    assert(i & 0xc0 == 0 && i & 0x100 == 0x100 && i & !0x1c0u32 == input & !0x1c0u32) by(bit_vector)
        requires i == (input & !0xc0u32) | 0x100;
    (l, i)
}

/// Where the terminator goes: over a final newline or the last byte.
fn password_end(got: usize, newline: bool) -> (r: usize)
    requires got <= 128, newline ==> got > 0,
    ensures r < 128, r as int == if newline || got == 128 { got as int - 1 } else { got as int },
{
    if newline || got == 128 { got - 1 } else { got }
}
}

/// # Safety
/// `buf` is null or writable for L_cuserid (20) bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cuserid(buf: *mut c_char) -> *mut c_char {
    static mut SHARED: [c_char; L_CUSERID] = [0; L_CUSERID];
    let mut storage = [0u64; 256];
    let mut account = core::mem::MaybeUninit::<Account>::uninit();
    let mut found = ptr::null_mut();
    // SAFETY: all outputs are live; a found record points into `storage`.
    unsafe {
        if !buf.is_null() {
            buf.write(0);
        }
        getpwuid_r(
            raw(107, [0; 6]) as u32,
            account.as_mut_ptr(),
            storage.as_mut_ptr().cast(),
            size_of_val(&storage),
            &raw mut found,
        );
        if found.is_null() {
            return buf;
        }
        let name = (*found).name;
        let mut n = 0;
        while n < L_CUSERID && name.add(n).read() != 0 {
            n += 1;
        }
        if n == L_CUSERID {
            return buf;
        }
        let out = if buf.is_null() {
            (&raw mut SHARED).cast()
        } else {
            buf
        };
        ptr::copy_nonoverlapping(name, out, n + 1);
        out
    }
}

/// Continue in a child; the parent exits without running handlers.
fn detach() -> bool {
    // SAFETY: both calls have no pointer arguments.
    unsafe {
        match fork() {
            0 => true,
            -1 => false,
            _ => _exit(0),
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn daemon(nochdir: i32, noclose: i32) -> i32 {
    // SAFETY: constant terminated paths and integer arguments only.
    unsafe {
        if nochdir == 0 && chdir(c"/".as_ptr()) != 0 {
            return -1;
        }
        if noclose == 0 {
            let fd = open(c"/dev/null".as_ptr(), 2);
            if fd < 0 {
                return -1;
            }
            let failed = dup2(fd, 0) < 0 || dup2(fd, 1) < 0 || dup2(fd, 2) < 0;
            if fd > 2 {
                close(fd);
            }
            if failed {
                return -1;
            }
        }
        if !detach() || setsid() < 0 || !detach() {
            return -1;
        }
    }
    0
}

/// # Safety
/// `prompt` is a readable C string. The result is a shared static buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getpass(prompt: *const c_char) -> *mut c_char {
    static mut SECRET: [u8; PASSWORD] = [0; PASSWORD];
    // SAFETY: descriptors are owned here and every buffer is live.
    unsafe {
        let fd = open(c"/dev/tty".as_ptr(), 0x80102);
        if fd < 0 {
            return ptr::null_mut();
        }
        let mut old = Termios {
            input: 0,
            output: 0,
            control: 0,
            local: 0,
            line: 0,
            chars: [0; 32],
            speeds: [0; 2],
        };
        tcgetattr(fd, &mut old);
        let mut new = old;
        (new.local, new.input) = secret_modes(old.local, old.input);
        tcsetattr(fd, 2, &new);
        tcdrain(fd);
        dprintf(fd, c"%s".as_ptr(), prompt);
        let secret = (&raw mut SECRET).cast::<u8>();
        let got = read(fd, secret.cast(), PASSWORD);
        if got >= 0 {
            let got = (got as usize).min(PASSWORD);
            let newline = got > 0 && secret.add(got - 1).read() == b'\n';
            secret.add(password_end(got, newline)).write(0);
        }
        tcsetattr(fd, 2, &old);
        dprintf(fd, c"\n".as_ptr());
        close(fd);
        if got < 0 {
            ptr::null_mut()
        } else {
            secret.cast()
        }
    }
}

/// # Safety
/// `out` must hold the next input line, whose length the interface cannot
/// limit. This is the inherent defect of `gets`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gets(out: *mut c_char) -> *mut c_char {
    // SAFETY: the standard stream is valid and locked for the whole line.
    unsafe {
        let f = stdin;
        flockfile(f);
        let mut n = 0;
        let mut c = getc_unlocked(f);
        while c != -1 && c != 10 {
            out.add(n).write(c as c_char);
            n += 1;
            c = getc_unlocked(f);
        }
        out.add(n).write(0);
        let ok = c == 10 || (feof(f) != 0 && n != 0);
        funlockfile(f);
        if ok { out } else { ptr::null_mut() }
    }
}
