//! One input item: bytes of a source up to a width, with one byte of pushback.
use super::{admits, space};

pub(super) trait Source {
    /// The next byte, or -1. A later call after -1 may give bytes again.
    fn read(&mut self) -> i32;
    /// Return `b`, which the last `read` gave.
    fn back(&mut self, b: u8);
}

pub(super) struct Item<S> {
    source: S,
    /// Zero is no limit.
    width: usize,
    /// Bytes taken since `open`.
    pub(super) count: usize,
    last: u8,
    ended: bool,
}
impl<S: Source> Item<S> {
    pub(super) fn new(source: S) -> Self {
        Self {
            source,
            width: 0,
            count: 0,
            last: 0,
            ended: false,
        }
    }
    pub(super) fn open(&mut self, width: usize) {
        self.width = width;
        self.count = 0;
        self.ended = false;
    }
    /// The next byte, or -1 from the first end on, which `unget` keeps.
    #[inline(always)]
    pub(super) fn get(&mut self) -> i32 {
        let b = if self.ended || !admits(self.width, self.count) {
            -1
        } else {
            self.source.read()
        };
        if b < 0 {
            self.ended = true;
        } else {
            self.count += 1;
            self.last = b as u8;
        }
        b
    }
    /// Return the byte of the last `get`, if it gave one.
    #[inline(always)]
    pub(super) fn unget(&mut self) {
        if !self.ended {
            self.source.back(self.last);
            self.count -= 1;
        }
    }
    /// The next byte that is not blank, or -1.
    pub(super) fn solid(&mut self) -> i32 {
        loop {
            let b = self.get();
            if b < 0 || !space(b as u8) {
                return b;
            }
        }
    }
    /// Skip blanks as an item of their own. Returns their number.
    pub(super) fn skip(&mut self) -> usize {
        self.open(0);
        self.solid();
        self.unget();
        self.count
    }
}

/// A terminated string, read only as far as the scan goes.
pub(super) struct Text(pub(super) *const u8);
impl Source for Text {
    #[inline(always)]
    fn read(&mut self) -> i32 {
        // SAFETY: the cursor never passes the terminator.
        let b = unsafe { self.0.read() };
        if b == 0 {
            return -1;
        }
        self.0 = self.0.wrapping_add(1);
        i32::from(b)
    }
    #[inline(always)]
    fn back(&mut self, _: u8) {
        self.0 = self.0.wrapping_sub(1);
    }
}
