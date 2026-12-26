#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Shell word expansion. The shell does the expansion and prints each word
//! with a terminating zero byte; this component screens WRDE_NOCMD input,
//! runs the shell and collects the words.
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::{error, publish, raw, word};

#[repr(C)]
pub struct Words {
    count: usize,
    list: *mut *mut c_char,
    offset: usize,
}
unsafe extern "C" {
    fn wordfree(w: *mut Words);
    fn fork() -> i32;
    fn execv(path: *const c_char, args: *const *const c_char) -> i32;
    fn _exit(status: i32) -> !;
    fn fdopen(fd: i32, mode: *const c_char) -> *mut c_void;
    fn getdelim(line: *mut *mut c_char, size: *mut usize, end: i32, f: *mut c_void) -> isize;
    fn feof(f: *mut c_void) -> i32;
    fn fclose(f: *mut c_void) -> i32;
    fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
}

const DOOFFS: i32 = 1;
const APPEND: i32 = 2;
const NOCMD: i32 = 4;
const REUSE: i32 = 8;
const SHOWERR: i32 = 16;
const NOSPACE: i32 = 1;
const BADCHAR: i32 = 2;
const CMDSUB: i32 = 4;
const SYNTAX: i32 = 5;
const CLOEXEC: usize = 0x80000;

verus! {
/// Slots for `i` stored words, one more word and the final null.
fn grown(capacity: usize) -> (r: Option<usize>)
    ensures
        r.is_some() ==> r.unwrap() as int == capacity as int + capacity as int / 2 + 10
            && r.unwrap() as int * 8 <= usize::MAX as int,
        r.is_none() ==> capacity as int > usize::MAX as int / 16,
{
    if capacity > usize::MAX / 16 { None } else { Some(capacity + capacity / 2 + 10) }
}

/// The reference refuses offsets whose table could overflow.
fn offset_fits(offset: usize) -> (r: bool)
    ensures r == (offset as int <= usize::MAX as int / 8 / 4),
{
    offset <= usize::MAX / 8 / 4
}
}

/// WRDE_NOCMD screening: reject command substitution and unquoted shell
/// metacharacters. Arithmetic `$((` opens a nesting level instead.
fn screen(text: &[u8]) -> i32 {
    let at = |i: usize| text.get(i).copied().unwrap_or(0);
    let (mut single, mut double, mut nesting) = (false, false, 0usize);
    let mut i = 0;
    while at(i) != 0 {
        match at(i) {
            b'\\' if !single => {
                i += 1;
                if at(i) == 0 {
                    return SYNTAX;
                }
            }
            b'\'' if !double => single = !single,
            b'"' if !single => double = !double,
            b'(' if nesting != 0 => nesting += 1,
            b')' if nesting != 0 => nesting -= 1,
            b'(' | b')' | b'\n' | b'|' | b'&' | b';' | b'<' | b'>' | b'{' | b'}' => {
                if !single && !double && nesting == 0 {
                    return BADCHAR;
                }
            }
            b'$' if !single && at(i + 1) == b'(' => {
                if at(i + 2) != b'(' {
                    return CMDSUB;
                }
                i += 2;
                nesting += 2;
            }
            b'`' if !single => return CMDSUB,
            _ => {}
        }
        i += 1;
    }
    0
}

fn close(fd: i32) {
    // SAFETY: closes a descriptor owned by this component.
    unsafe {
        raw(3, [word(fd), 0, 0, 0, 0, 0]);
    }
}
fn reap(pid: i32) {
    let mut status = 0i32;
    loop {
        // SAFETY: valid status output. waitpid sets errno on failure.
        let r = unsafe {
            raw(
                61,
                [word(pid), (&raw mut status).expose_provenance(), 0, 0, 0, 0],
            )
        };
        publish(r);
        if error(r) != 4 {
            return;
        }
    }
}

/// Runs the shell in the forked child. `$1` is the text, `$2` a redirection.
unsafe fn run_shell(text: *const c_char, show: bool, out: i32) -> ! {
    // SAFETY: single-threaded child, terminated constant strings.
    unsafe {
        if out == 1 {
            raw(72, [1, 2, 0, 0, 0, 0]);
        } else {
            raw(33, [word(out), 1, 0, 0, 0, 0]);
        }
        let quiet = if show { c"" } else { c"2>/dev/null" };
        let args = [
            c"sh".as_ptr(),
            c"-c".as_ptr(),
            c"eval \"printf %s\\\\\\\\0 x $1 $2\"".as_ptr(),
            c"sh".as_ptr(),
            text,
            quiet.as_ptr(),
            ptr::null(),
        ];
        execv(c"/bin/sh".as_ptr(), args.as_ptr());
        _exit(1)
    }
}

unsafe fn next_word(f: *mut c_void) -> *mut c_char {
    let (mut p, mut n) = (ptr::null_mut(), 0);
    // SAFETY: getdelim allocates the line it returns.
    unsafe {
        if getdelim(&raw mut p, &raw mut n, 0, f) < 0 {
            free(p.cast());
            return ptr::null_mut();
        }
    }
    p
}

unsafe fn expand(text: *const c_char, out: &mut Words, flags: i32) -> i32 {
    // SAFETY: the caller's contract covers `text`, `out` and any old list.
    unsafe {
        if flags & REUSE != 0 {
            wordfree(out);
        }
        if flags & NOCMD != 0 {
            let e = screen(CStr::from_ptr(text).to_bytes());
            if e != 0 {
                return e;
            }
        }
        let (mut list, mut i) = (ptr::null_mut::<*mut c_char>(), 0);
        if flags & APPEND != 0 {
            list = out.list;
            i = out.count;
        }
        let no_space = |out: &mut Words| {
            if flags & APPEND == 0 {
                out.count = 0;
                out.list = ptr::null_mut();
            }
            NOSPACE
        };
        if flags & DOOFFS != 0 {
            if !offset_fits(out.offset) {
                return no_space(out);
            }
            i += out.offset;
        } else {
            out.offset = 0;
        }
        let mut pipe = [0i32; 2];
        if publish(raw(
            293,
            [pipe.as_mut_ptr().expose_provenance(), CLOEXEC, 0, 0, 0, 0],
        )) < 0
        {
            return no_space(out);
        }
        let old = gate::block(u64::MAX);
        let pid = fork();
        gate::restore(old);
        if pid < 0 {
            close(pipe[0]);
            close(pipe[1]);
            return no_space(out);
        }
        if pid == 0 {
            run_shell(text, flags & SHOWERR != 0, pipe[1]);
        }
        close(pipe[1]);
        let f = fdopen(pipe[0], c"r".as_ptr());
        if f.is_null() {
            close(pipe[0]);
            raw(62, [word(pid), 9, 0, 0, 0, 0]);
            reap(pid);
            return no_space(out);
        }
        let mut capacity = if list.is_null() { 0 } else { i + 1 };
        // The shell prints a leading `x`. Without it the text did not parse.
        free(next_word(f).cast());
        if feof(f) != 0 {
            fclose(f);
            reap(pid);
            return SYNTAX;
        }
        loop {
            let w = next_word(f);
            if w.is_null() {
                break;
            }
            if i + 1 >= capacity {
                let bigger = grown(capacity.max(i))
                    .map(|n| (n, realloc(list.cast(), n * 8).cast::<*mut c_char>()))
                    .filter(|b| !b.1.is_null());
                let Some((n, moved)) = bigger else {
                    free(w.cast());
                    break;
                };
                capacity = n;
                list = moved;
            }
            list.add(i).write(w);
            i += 1;
            list.add(i).write(ptr::null_mut());
        }
        let e = if feof(f) != 0 { 0 } else { NOSPACE };
        fclose(f);
        reap(pid);
        if list.is_null() {
            list = calloc(i + 1, 8).cast();
        }
        out.list = list;
        out.count = i;
        if flags & DOOFFS != 0 {
            if !list.is_null() {
                for k in 0..out.offset {
                    list.add(k).write(ptr::null_mut());
                }
            }
            out.count -= out.offset;
        }
        e
    }
}

/// # Safety
/// `text` is a readable C string; `out` is writable and, with WRDE_APPEND or
/// WRDE_REUSE, holds the result of an earlier successful call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wordexp(text: *const c_char, out: *mut Words, flags: i32) -> i32 {
    let mut state = 0;
    // SAFETY: forwarded contract; the cancel state is restored.
    unsafe {
        pthread_setcancelstate(1, &raw mut state);
        let r = expand(text, &mut *out, flags);
        pthread_setcancelstate(state, ptr::null_mut());
        r
    }
}
