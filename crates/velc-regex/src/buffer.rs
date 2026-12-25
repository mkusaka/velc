//! A growable array over the C allocator whose growth can fail.
//!
//! Every allocation of the engine goes through `Buf`, so an error path frees
//! what it owns when the values are dropped.
use crate::{SPACE, bounds::grown, capture::window};
use core::{
    ffi::c_void,
    mem::size_of,
    ops::{Deref, DerefMut},
    ptr::NonNull,
    slice,
};

unsafe extern "C" {
    pub fn malloc(n: usize) -> *mut c_void;
    pub fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    pub fn free(p: *mut c_void);
}

/// Invariant: `data` holds `cap` elements from `realloc` (or none when `cap`
/// is zero), of which the first `len` are initialised. `T` never needs more
/// than the alignment of `malloc`.
pub struct Buf<T: Copy> {
    data: NonNull<T>,
    len: usize,
    cap: usize,
}

impl<T: Copy> Buf<T> {
    pub const fn new() -> Self {
        const { assert!(size_of::<T>() != 0 && align_of::<T>() <= 16) };
        Self {
            data: NonNull::dangling(),
            len: 0,
            cap: 0,
        }
    }

    pub fn filled(len: usize, value: T) -> Result<Self, i32> {
        let mut buf = Self::new();
        if len > 0 {
            buf.reserve(len)?;
        }
        for i in 0..len {
            // SAFETY: `reserve` made room for `len` elements.
            unsafe { buf.data.add(i).write(value) };
        }
        buf.len = len;
        Ok(buf)
    }

    /// Makes room for `need` elements in total.
    fn reserve(&mut self, need: usize) -> Result<(), i32> {
        if need <= self.cap {
            return Ok(());
        }
        let limit = isize::MAX as usize / const { size_of::<T>() };
        let cap = grown(self.cap, need, limit).ok_or(SPACE)?;
        let old = if self.cap == 0 {
            core::ptr::null_mut()
        } else {
            self.data.as_ptr()
        };
        // SAFETY: `old` is null or the live block, and the size cannot wrap.
        let data = unsafe { realloc(old.cast(), cap * size_of::<T>()) };
        self.data = NonNull::new(data.cast()).ok_or(SPACE)?;
        self.cap = cap;
        Ok(())
    }

    pub fn push(&mut self, value: T) -> Result<(), i32> {
        self.reserve(self.len + 1)?;
        // SAFETY: there is room for one more element.
        unsafe { self.data.add(self.len).write(value) };
        self.len += 1;
        Ok(())
    }

    pub fn extend(&mut self, values: &[T]) -> Result<(), i32> {
        self.reserve(self.len.checked_add(values.len()).ok_or(SPACE)?)?;
        for value in values {
            // SAFETY: there is room for all values.
            unsafe { self.data.add(self.len).write(*value) };
            self.len += 1;
        }
        Ok(())
    }

    pub fn pop(&mut self) -> Option<T> {
        let value = *self.last()?;
        self.len -= 1;
        Some(value)
    }

    pub fn truncate(&mut self, len: usize) {
        self.len = self.len.min(len);
    }
}

impl<T: Copy> Deref for Buf<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        // SAFETY: the type invariant.
        unsafe { slice::from_raw_parts(self.data.as_ptr(), self.len) }
    }
}

impl<T: Copy> DerefMut for Buf<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: the type invariant.
        unsafe { slice::from_raw_parts_mut(self.data.as_ptr(), self.len) }
    }
}

impl<T: Copy> Drop for Buf<T> {
    fn drop(&mut self) {
        if self.cap != 0 {
            // SAFETY: the block came from `realloc` and has no other owner.
            unsafe { free(self.data.as_ptr().cast()) };
        }
    }
}

/// A part of a `Buf`, kept by index because the buffer may move.
#[derive(Clone, Copy, Default)]
pub struct Range {
    pub start: u32,
    pub len: u32,
}

impl Range {
    pub const EMPTY: Range = Range { start: 0, len: 0 };

    /// The part between two buffer lengths.
    pub fn between(start: usize, end: usize) -> Result<Range, i32> {
        match (u32::try_from(start), u32::try_from(end)) {
            (Ok(start), Ok(end)) if start <= end => Ok(Range {
                start,
                len: end - start,
            }),
            _ => Err(SPACE),
        }
    }

    pub fn of<T>(self, all: &[T]) -> &[T] {
        let start = self.start as usize;
        window(start, self.len as usize, all.len())
            .and_then(|end| all.get(start..end))
            .unwrap_or(&[])
    }

    pub fn indices(self) -> core::ops::Range<usize> {
        let start = self.start as usize;
        start..start + self.len as usize
    }
}

/// A work stack that is full where TRE's one is. TRE keeps the fields of a
/// frame as separate items; `cost` is their number.
pub struct Stack<T: Copy> {
    frames: Buf<(T, u32)>,
    used: usize,
}

const STACK_ITEMS: usize = 1_024_000;

impl<T: Copy> Stack<T> {
    pub const fn new() -> Self {
        Self::above(0)
    }

    /// A stack that continues one which already holds `used` items.
    pub const fn above(used: usize) -> Self {
        Self {
            frames: Buf::new(),
            used,
        }
    }

    /// Reuses an empty stack above `used` items of another one.
    pub fn rebase(&mut self, used: usize) {
        self.frames.truncate(0);
        self.used = used;
    }

    pub fn used(&self) -> usize {
        self.used
    }

    pub fn push(&mut self, frame: T, cost: u32) -> Result<(), i32> {
        let used = self.used + cost as usize;
        if used > STACK_ITEMS {
            return Err(SPACE);
        }
        self.frames.push((frame, cost))?;
        self.used = used;
        Ok(())
    }

    pub fn pop(&mut self) -> Option<T> {
        let (frame, cost) = self.frames.pop()?;
        self.used -= cost as usize;
        Some(frame)
    }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/regex.rs"]
mod bounded;
