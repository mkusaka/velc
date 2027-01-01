//! The array of the regex engine: one operation from any valid state of up to
//! `MOST` elements gives the elements of a plain array and a valid state, uses
//! no memory outside of its block, and leaves the block to `free` once. Since
//! the state is any valid one, this covers operations in any order while the
//! array stays within the bound. The allocator may fail at any time, and then
//! the elements stay.
use super::*;
use crate::block::realloc;
use crate::heap::{Own, free};
use core::ffi::c_void;

const MOST: usize = 9;
const ADDED: usize = 3;

unsafe extern "C" {
    #[link_name = "malloc"]
    fn block(n: usize) -> *mut c_void;
    #[link_name = "free"]
    fn release(p: *mut c_void);
}

/// `realloc` that may fail; it always moves the block, whose elements are
/// `OLD`. CBMC checks every use of the old block. The two sizes are the only
/// ones that the harnesses can ask for, and constants keep the formula small.
unsafe extern "C" fn realloc_or_not(old: *mut c_void, size: usize) -> *mut c_void {
    // SAFETY: the contract of `realloc`.
    unsafe {
        if kani::any() {
            return core::ptr::null_mut();
        }
        let new = if size == 32 {
            block(32)
        } else {
            assert!(size == if old.is_null() { 36 } else { 64 });
            if old.is_null() { block(36) } else { block(64) }
        };
        if !old.is_null() {
            let (from, to) = (old.cast::<u32>(), new.cast::<u32>());
            for i in 0..OLD {
                to.add(i).write(from.add(i).read());
            }
            release(old);
        } else {
            LIVE += 1;
        }
        new
    }
}
static mut OLD: usize = 0;

/// Blocks that nobody freed yet.
static mut LIVE: usize = 0;

unsafe extern "C" fn free_counted(p: *mut u8, _own: Tracked<Option<Own>>) {
    // SAFETY: the contract of `free`; the harness has one thread.
    unsafe {
        LIVE -= 1;
        release(p.cast());
    }
}

/// Runs `test`, which drops its array, and checks that no block is left.
fn no_block_left(test: impl FnOnce()) {
    test();
    // SAFETY: the harness has one thread.
    assert!(unsafe { LIVE } == 0);
}

/// Any valid state with `cap` elements of room, and its elements.
fn any_buf(cap: usize) -> (Buf<u32>, [u32; MOST]) {
    let model: [u32; MOST] = kani::any();
    let len = kani::any_where(|n: &usize| *n <= cap);
    let mut buf = Buf::new();
    if cap != 0 {
        // SAFETY: a new block of `cap` elements.
        unsafe {
            let data = block(cap * 4).cast::<u32>();
            for i in 0..cap {
                data.add(i).write(model[i]);
            }
            buf.data = NonNull::new(data).unwrap();
            OLD = cap;
            LIVE = 1;
        }
    }
    (buf.cap, buf.len) = (cap, len);
    (buf, model)
}

fn same(buf: &Buf<u32>, model: &[u32], len: usize) {
    assert!(buf.len() == len && len <= buf.cap);
    if len < buf.cap {
        // SAFETY: none is claimed; CBMC checks that the block has `cap`
        // elements.
        unsafe { buf.data.add(buf.cap - 1).write(0) };
    }
    let at = kani::any_where(|n: &usize| *n < model.len());
    assert!(buf.get(at).copied() == if at < len { Some(model[at]) } else { None });
}

/// `extend` and `push` for a block of `cap` elements.
fn grow(cap: usize) {
    let (mut buf, old) = any_buf(cap);
    let len = buf.len();
    let mut model = [0; MOST + ADDED];
    model[..MOST].copy_from_slice(&old);
    let values: [u32; ADDED] = kani::any();
    let count = kani::any_where(|n: &usize| *n <= ADDED);
    let done = if count == 1 && kani::any() {
        buf.push(values[0])
    } else {
        buf.extend(&values[..count])
    };
    if done.is_ok() {
        for i in 0..count {
            model[len + i] = values[i];
        }
        same(&buf, &model, len + count);
    } else {
        assert!(len + count > cap);
        // Refuse a changed capacity before any use as a pointer bound.
        #[cfg(target_arch = "x86_64")]
        assert!(buf.cap == cap);
        same(&buf, &model, len);
    }
}

#[kani::proof]
#[kani::stub(realloc, realloc_or_not)]
#[kani::stub(free, free_counted)]
#[kani::unwind(14)]
fn grow_from_nothing() {
    no_block_left(|| grow(0));
}

#[kani::proof]
#[kani::stub(realloc, realloc_or_not)]
#[kani::stub(free, free_counted)]
#[kani::unwind(14)]
fn grow_a_block() {
    no_block_left(|| grow(8));
}

#[kani::proof]
#[kani::stub(free, free_counted)]
#[kani::unwind(14)]
fn shrink() {
    no_block_left(|| {
        let (mut buf, model) = any_buf(MOST);
        let len = buf.len();
        if kani::any() {
            let expected = if len == 0 { None } else { Some(model[len - 1]) };
            assert!(buf.pop() == expected);
            same(&buf, &model, len.saturating_sub(1));
        } else {
            let to = kani::any();
            buf.truncate(to);
            same(&buf, &model, len.min(to));
        }
    });
}

#[kani::proof]
#[kani::stub(realloc, realloc_or_not)]
#[kani::stub(free, free_counted)]
#[kani::unwind(14)]
fn filled() {
    no_block_left(|| {
        let len = kani::any_where(|n: &usize| *n <= MOST);
        let value: u32 = kani::any();
        if let Ok(buf) = Buf::filled(len, value) {
            same(&buf, &[value; MOST], len);
        } else {
            assert!(len != 0);
        }
    });
}
