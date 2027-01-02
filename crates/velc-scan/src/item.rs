//! One input item: bytes of a source up to a width, with one byte of pushback.
use super::super::caller::Text;
use super::{Sum, admits, space};
use vstd::prelude::*;

verus! {
pub(super) trait Source: Sized {
    const BUFFERED: bool;
    /// The next byte, or a negative number. A later call after that may give bytes again.
    fn read(&mut self)->i32;
    /// Return `b`, which the last `read` gave.
    fn back(&mut self,b:u8);

    /// Look ahead without refilling. Strings have a sentinel instead of a measured bound.
    spec fn unread(&self) -> Seq<u8>;
    fn bound(&self) -> (n: usize)
        ensures n == self.unread().len() || n == usize::MAX;
    fn byte(&self, i: usize) -> (b: u8)
        requires i <= self.unread().len(),
        ensures b == if i < self.unread().len() { self.unread()[i as int] } else { 0u8 },
            b != 0 ==> i < usize::MAX;
    fn consume(&mut self, n: usize)
        requires n <= old(self).unread().len(),
        ensures final(self).unread() == old(self).unread().skip(n as int);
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
    pub(super) closed spec fn remaining(&self) -> Seq<u8> { self.source.unread() }

    /// A whole decimal field in the current window. Leave the source untouched
    /// for the general scanner on refill, missing digits or possible overflow.
    #[inline(always)]
    pub(super) fn decimal_field(&mut self, width: usize) -> (r: Option<(usize, u64)>)
        ensures
            r.is_none() ==> *final(self) == *old(self),
            r.is_some() ==> 0 < r.unwrap().0 <= old(self).remaining().len()
                && final(self).remaining() == old(self).remaining().skip(r.unwrap().0 as int),
    {
        let bound = self.source.bound();
        let mut i = 0usize;
        while i < bound && space(self.source.byte(i))
            invariant i <= bound, i <= self.source.unread().len(),
            decreases bound - i,
        { i += 1; }
        if i == bound { return None; }
        let limited = width != 0 && width <= bound - i;
        let end = if limited { i + width } else { bound };
        let first = self.source.byte(i);
        let negative = first == 45;
        if negative || first == 43 { i += 1; }
        if i == end { return None; }
        let ghost start = i;
        let digit = self.source.byte(i);
        if digit < 48 || digit > 57 { return None; }
        let mut sum = Sum::new(10);
        sum.decimal(digit as u64 - 48);
        i += 1;
        // Without a width, byte itself stops at the window edge or string zero.
        while !limited || i < end
            invariant
                start < i <= end <= bound, i <= self.source.unread().len(),
                bound == self.source.unread().len() || bound == usize::MAX,
                !limited ==> end == bound,
                sum.wf(), sum.base == 10, !sum.over, sum.digits@.len() == i - start,
                forall|k: int| 0 <= k < i - start ==> #[trigger] sum.digits@[k] + 48 == self.source.unread()[start + k],
            decreases end - i,
        {
            let b = self.source.byte(i);
            if b < 48 || b > 57 { break; }
            if sum.value >= 1844674407370955161 { return None; }
            sum.decimal(b as u64 - 48);
            i += 1;
        }
        if i == bound && !limited { return None; }
        self.source.consume(i);
        Some((i, sum.signed(negative)))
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
    const BUFFERED: bool = false;
    #[inline(always)]
    closed spec fn unread(&self) -> Seq<u8> { self.now.rest() }
    #[inline(always)]
    fn bound(&self) -> usize { usize::MAX }
    #[inline(always)]
    fn byte(&self, i: usize) -> u8 { self.now.look(i) }
    #[inline(always)]
    fn consume(&mut self, n: usize) { self.now.pass(n); }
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
