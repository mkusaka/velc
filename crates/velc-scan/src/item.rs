//! One input item: bytes of a source up to a width, with one byte of pushback.
use super::super::caller::Text;
use super::{admits, space};
use vstd::prelude::*;

verus! {
pub(super) trait Source: Sized {
    /// The next byte, or a negative number. A later call after that may give bytes again.
    fn read(&mut self)->i32;
    /// Return `b`, which the last `read` gave.
    fn back(&mut self,b:u8);
}

pub(super) struct Item<S> {
    source:S,
    /// Zero is no limit.
    width:usize,
    /// Bytes taken since `open`.
    count:usize,
    last:u8,
    ended:bool,
}
impl<S:Source> Item<S> {
    pub(super) fn new(source:S)->Self {
        Self{source,width:0,count:0,last:0,ended:false}
    }
    /// The number of bytes since `open`.
    #[inline(always)]
    pub(super) fn taken(&self)->usize {self.count}
    pub(super) fn open(&mut self,width:usize) {
        self.width=width;
        self.count=0;
        self.ended=false;
    }
    /// The next byte, or -1 from the first end on, which `unget` keeps.
    #[inline(always)]
    pub(super) fn get(&mut self)->i32 {
        let b=if self.ended || !admits(self.width,self.count) {-1} else {self.source.read()};
        if b<0 {
            self.ended=true;
        } else {
            self.count=self.count.wrapping_add(1);
            self.last=b as u8;
        }
        b
    }
    /// Return the byte of the last `get`, if it gave one.
    #[inline(always)]
    pub(super) fn unget(&mut self) {
        if !self.ended {
            self.source.back(self.last);
            self.count=self.count.wrapping_sub(1);
        }
    }
    /// The next byte that is not blank, or -1.
    #[verifier::exec_allows_no_decreases_clause]
    pub(super) fn solid(&mut self)->i32 {
        loop {
            let b=self.get();
            if b<0 || !space(b as u8) {return b;}
        }
    }
    /// Skip blanks as an item of their own. Returns their number.
    pub(super) fn skip(&mut self)->usize {
        self.open(0);
        self.solid();
        self.unget();
        self.count
    }
}

/// A terminated string, read only as far as the scan goes, and its place before
/// the last byte.
pub(super) struct Chars<'a> {
    now:Text<'a,u8>,
    before:Text<'a,u8>,
}
impl<'a> Chars<'a> {
    #[inline(always)]
    pub(super) fn new(text:Text<'a,u8>)->(r:Self)
    {
        Self{before:text.again(),now:text}
    }
}
impl<'a> Source for Chars<'a> {
    #[inline(always)]
    fn read(&mut self)->i32 {
        let b=*self.now.peek();
        if b==0 {return -1;}
        self.before=self.now.again();
        self.now.skip();
        b as i32
    }
    #[inline(always)]
    fn back(&mut self,b:u8) {
        let _=b;
        self.now=self.before.again();
    }
}
}
