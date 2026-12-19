#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    ffi::{c_char, c_void},
    ptr,
};
use vstd::prelude::*;
unsafe extern "C" {
    fn __ctype_get_mb_cur_max() -> usize;
    fn mbtowc(d: *mut i32, s: *const u8, n: usize) -> i32;
    fn towlower(c: u32) -> u32;
    fn towupper(c: u32) -> u32;
    fn wctype(name: *const c_char) -> usize;
    fn iswctype(c: u32, tag: usize) -> i32;
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}
const BADPAT: i32 = 2;
const ECOLLATE: i32 = 3;
const ECTYPE: i32 = 4;
const EESCAPE: i32 = 5;
const ESUBREG: i32 = 6;
const EBRACK: i32 = 7;
const EPAREN: i32 = 8;
const EBRACE: i32 = 9;
const BADBR: i32 = 10;
const ERANGE: i32 = 11;
const SPACE: i32 = 12;
const BADRPT: i32 = 13;
const N: usize = 256;
const G: usize = 16;
#[repr(C)]
pub struct Regex {
    count: usize,
    opaque: *mut Compiled,
    pad: [usize; 4],
    count2: usize,
    pad2: u8,
}
use capture::{ABSENT, Span, begin, extent, finish, match_span, publish, window};
mod capture;
const EMPTY: Node = Node::Empty;
#[derive(Clone, Copy)]
enum Node {
    Empty,
    Bytes([u64; 4], bool),
    Scalar(u32),
    WideSet(usize, usize, bool),
    Dot,
    Backref(usize),
    Start,
    End,
    Seq(usize, usize),
    Choice(usize, usize),
    Group(usize, usize, usize),
    Rep(usize, usize, usize),
}
#[derive(Clone, Copy)]
enum SetAtom {
    Range(u32, u32),
    Class(usize),
}
struct Compiled {
    nodes: [Node; N],
    used: usize,
    groups: usize,
    root: usize,
    flags: i32,
    utf: bool,
    sets: [SetAtom; N],
    set_used: usize,
}
struct Parser<'a> {
    p: &'a [u8],
    at: usize,
    c: &'a mut Compiled,
    ere: bool,
    depth: u32,
    closed: u16,
    nullable: u16,
}
verus! {
fn char_advance(p:usize,cap:usize,w:i32)->(r:Option<usize>)
    requires p<=cap,
    ensures match r {
       Some(q)=>p<q<=cap&&q==p+w&&1<=w<=4,
       None=>w<1||w>4||w>cap-p,
    },
{
  if !(1..=4).contains(&w)||w as usize>cap-p{None}else{Some(p+w as usize)}
}
fn regex_range(x:u32,a:u32,b:u32)->(r:bool) ensures r==(a<=x<=b) {a<=x&&x<=b}
fn advances(a:usize,b:usize)->(r:bool) ensures r==(b>a){b>a}
fn spend(n:u32)->(r:Option<u32>) ensures r.is_some()==(n>0),r.is_some()==>(r.unwrap()+1==n)
{if n>0{Some(n-1)}else{None}}
fn better(end:usize,best:usize)->(r:bool) ensures r==(end>best){end>best}
// musl maps unsigned high bytes to opaque DF80..DFFF units in C.
// Raw unsigned bytes are order-isomorphic to those code units.
spec fn c_codeunit(b:u8)->int {if b < 128 {b as int}else{0xdf00+b as int}}
fn valid_range(a:u8,b:u8)->(r:bool)
    ensures r==(a<=b), r==(c_codeunit(a)<=c_codeunit(b))
{a<=b}
#[inline(always)]
fn byte_location(b:u8)->(r:(usize,u32))
    ensures r.0<4, r.1<64, r.0 as int * 64 + r.1 as int == b as int
{ (b as usize / 64, (b % 64) as u32) }
fn accum(old:u32,d:u32)->(r:Option<u32>)
 requires old<=255,d<10
 ensures r.is_some()==(old*10+d<=255),r.is_some()==>(r.unwrap()==old*10+d)
{let n=old*10+d;if n<=255{Some(n)}else{None}}
fn take_result_len(l:usize,n:usize)->(r:usize)
 ensures r<=l,n>0 ==> r<n,n>0 ==> (r==l||r+1==n)
{if n==0{0}else if l<n{l}else{n-1}}
fn capture_len(first:i64,end:i64)->(r:i64)
 ensures r==if first<0||end<first{-1int}else{end as int-first}
{if first<0||end<first{-1}else{end-first}}

}
impl Parser<'_> {
    fn push(&mut self, n: Node) -> Result<usize, i32> {
        let i = self.c.used;
        *self.c.nodes.get_mut(i).ok_or(SPACE)? = n;
        self.c.used = i + 1;
        Ok(i)
    }
    fn peek(&self) -> u8 {
        self.p.get(self.at).copied().unwrap_or(0)
    }
    fn peek2(&self) -> u8 {
        self.p.get(self.at + 1).copied().unwrap_or(0)
    }
    fn take(&mut self) -> u8 {
        let b = self.peek();
        if b != 0 {
            self.at += 1;
        }
        b
    }
    fn op(&self, c: u8) -> bool {
        if self.ere {
            self.peek() == c
        } else {
            self.peek() == b'\\' && self.peek2() == c
        }
    }
    fn skip_op(&mut self) {
        self.at += if self.ere { 1 } else { 2 }
    }
    fn expr(&mut self) -> Result<usize, i32> {
        let mut a = self.seq()?;
        while self.ere && self.op(b'|') {
            self.skip_op();
            let b = self.seq()?;
            a = self.push(Node::Choice(a, b))?;
        }
        Ok(a)
    }
    fn seq(&mut self) -> Result<usize, i32> {
        let mut root = None;
        while self.peek() != 0 && !self.op(b')') && !(self.ere && self.op(b'|')) {
            let a = self.atom(root.is_none())?;
            let a = self.quant(a)?;
            root = Some(match root {
                None => a,
                Some(b) => self.push(Node::Seq(b, a))?,
            });
        }
        match root {
            Some(x) => Ok(x),
            None => self.push(Node::Empty),
        }
    }
    fn admits_empty(&self, i: usize) -> bool {
        match self.c.nodes.get(i).copied() {
            Some(Node::Empty | Node::Start | Node::End) => true,
            Some(Node::Choice(a, b)) => self.admits_empty(a) || self.admits_empty(b),
            Some(Node::Seq(a, b)) => self.admits_empty(a) && self.admits_empty(b),
            Some(Node::Group(a, _, _)) => self.admits_empty(a),
            Some(Node::Rep(a, n, _)) => n == 0 || self.admits_empty(a),
            _ => false,
        }
    }
    fn atom(&mut self, first: bool) -> Result<usize, i32> {
        if self.op(b'(') {
            if self.depth >= 24 || self.c.groups + 1 >= G {
                return Err(SPACE);
            }
            self.skip_op();
            self.c.groups += 1;
            let idx = self.c.groups;
            self.depth += 1;
            let a = self.expr()?;
            self.depth -= 1;
            if !self.op(b')') {
                return Err(EPAREN);
            }
            self.skip_op();
            self.closed |= 1u16 << idx;
            if self.admits_empty(a) {
                self.nullable |= 1u16 << idx;
            }
            return self.push(Node::Group(a, idx, self.c.groups));
        }
        let b = self.take();
        let n = match b {
            b'[' => {
                return if self.c.utf {
                    self.wide_class()
                } else {
                    self.class()
                };
            }
            b'.' => Node::Dot,
            b'^' if self.ere || first => Node::Start,
            b'$' if self.ere || self.peek() == 0 || self.op(b')') => Node::End,
            b'*' if self.ere || !first => return Err(BADRPT),
            b'+' | b'?' if self.ere => return Err(BADRPT),
            b'\\' => {
                let escaped = self.take();
                if escaped == 0 {
                    return Err(EESCAPE);
                }
                if !self.ere && matches!(escaped, b'1'..=b'9') {
                    let i = usize::from(escaped - b'0');
                    if self.closed & (1u16 << i) == 0 {
                        return Err(ESUBREG);
                    }
                    if self.nullable & (1u16 << i) != 0 {
                        return Err(-1);
                    }
                    return self.push(Node::Backref(i));
                }
                if !self.ere && matches!(escaped, b'{' | b'}') {
                    return Err(BADRPT);
                }
                if escaped >= 128 && self.c.utf {
                    self.wide_literal()?
                } else {
                    literal(escaped)
                }
            }
            _ if b >= 128 && self.c.utf => self.wide_literal()?,
            _ => literal(b),
        };
        self.push(n)
    }
    fn decimal(&mut self) -> Result<Option<usize>, i32> {
        let mut x = None;
        while self.peek().is_ascii_digit() {
            let n = accum(x.unwrap_or(0), u32::from(self.take() - b'0')).ok_or(BADBR)?;
            x = Some(n);
        }
        Ok(x.map(|n| n as usize))
    }

    fn quant(&mut self, a: usize) -> Result<usize, i32> {
        let (lo, hi) = match self.peek() {
            b'*' => {
                self.take();
                (0, usize::MAX)
            }
            b'+' if self.ere => {
                self.take();
                (1, usize::MAX)
            }
            b'?' if self.ere => {
                self.take();
                (0, 1)
            }
            _ if self.op(b'{') => {
                self.skip_op();
                let lo = self.decimal()?.ok_or(BADBR)?;
                let hi = if self.peek() == b',' {
                    self.take();
                    self.decimal()?.unwrap_or(usize::MAX)
                } else {
                    lo
                };
                if !self.op(b'}') {
                    return Err(BADBR);
                }
                self.skip_op();
                if hi < lo {
                    return Err(BADBR);
                }
                (lo, hi)
            }
            _ => return Ok(a),
        };
        if self.peek() == b'*' || self.ere && matches!(self.peek(), b'+' | b'?') || self.op(b'{') {
            return Err(BADRPT);
        }
        self.push(Node::Rep(a, lo, hi))
    }
    fn wide_literal(&mut self) -> Result<Node, i32> {
        self.at -= 1;
        self.scalar().map(Node::Scalar)
    }
    fn scalar(&mut self) -> Result<u32, i32> {
        let (value, next) = character(self.p, self.at, true).ok_or(BADPAT)?;
        self.at = next;
        Ok(value)
    }
    fn wide_class(&mut self) -> Result<usize, i32> {
        let neg = self.peek() == b'^';
        if neg {
            self.take();
        }
        let start = self.c.set_used;
        let mut first = true;
        while self.peek() != 0 {
            let a = self.scalar()?;
            if a == 93 && !first {
                return self.push(Node::WideSet(start, self.c.set_used, neg));
            }
            first = false;
            if a == 91 && matches!(self.peek(), b'.' | b'=') {
                return Err(ECOLLATE);
            }
            let atom = if a == 91 && self.peek() == b':' {
                self.take();
                let mut b = [0u8; 16];
                let mut i = 0;
                while self.peek().is_ascii_alphabetic() {
                    if i >= 15 {
                        return Err(ECTYPE);
                    }
                    *b.get_mut(i).ok_or(ECTYPE)? = self.take();
                    i += 1;
                }
                if self.take() != b':' || self.take() != b']' {
                    return Err(ECTYPE);
                }
                let k = unsafe { wctype(b.as_ptr().cast()) };
                if k == 0 {
                    return Err(ECTYPE);
                }
                SetAtom::Class(k)
            } else if self.peek() == b'-' && !matches!(self.peek2(), 0 | b']') {
                self.take();
                let end = self.scalar()?;
                if a > end || self.peek() == b'-' && !matches!(self.peek2(), 0 | b']') {
                    return Err(ERANGE);
                }
                SetAtom::Range(a, end)
            } else {
                SetAtom::Range(a, a)
            };
            let i = self.c.set_used;
            *self.c.sets.get_mut(i).ok_or(SPACE)? = atom;
            self.c.set_used = i + 1;
        }
        Err(EBRACK)
    }
    fn class(&mut self) -> Result<usize, i32> {
        let neg = self.peek() == b'^';
        if neg {
            self.take();
        }
        let mut bits = [0; 4];
        let mut first = true;
        while self.peek() != 0 {
            let a = self.take();
            if a == b']' && !first {
                return self.push(Node::Bytes(bits, neg));
            }
            first = false;
            if a == b'[' && matches!(self.peek(), b'.' | b'=') {
                return Err(ECOLLATE);
            }
            if a == b'[' && self.peek() == b':' {
                self.take();
                let start = self.at;
                while self.peek().is_ascii_alphabetic() {
                    self.take();
                }
                let name = self.p.get(start..self.at).ok_or(ECTYPE)?;
                if self.take() != b':' || self.take() != b']' {
                    return Err(ECTYPE);
                }
                for b in 0..=127u8 {
                    if class_bit(name, b)? {
                        set(&mut bits, b)
                    }
                }
            } else if self.peek() == b'-' && !matches!(self.peek2(), 0 | b']') {
                self.take();
                let end = self.take();
                if !valid_range(a, end) {
                    return Err(ERANGE);
                }
                if self.peek() == b'-' && !matches!(self.peek2(), 0 | b']') {
                    return Err(ERANGE);
                }
                for b in a..=end {
                    set(&mut bits, b)
                }
            } else {
                set(&mut bits, a)
            }
        }
        Err(EBRACK)
    }
}
fn set(m: &mut [u64; 4], b: u8) {
    let (word, bit) = byte_location(b);
    if let Some(i) = m.get_mut(word) {
        *i |= 1u64 << bit;
    }
}
fn has(m: &[u64; 4], b: u8) -> bool {
    let (word, bit) = byte_location(b);
    m.get(word).is_some_and(|i| *i & (1u64 << bit) != 0)
}
fn literal(b: u8) -> Node {
    let mut m = [0; 4];
    set(&mut m, b);
    Node::Bytes(m, false)
}
fn class_bit(n: &[u8], b: u8) -> Result<bool, i32> {
    Ok(match n {
        b"alnum" => b.is_ascii_alphanumeric(),
        b"alpha" => b.is_ascii_alphabetic(),
        b"blank" => matches!(b, 9 | 32),
        b"cntrl" => b.is_ascii_control(),
        b"digit" => b.is_ascii_digit(),
        b"graph" => b.is_ascii_graphic(),
        b"lower" => b.is_ascii_lowercase(),
        b"print" => b == 32 || b.is_ascii_graphic(),
        b"punct" => b.is_ascii_punctuation(),
        b"space" => matches!(b, 9..=13 | 32),
        b"upper" => b.is_ascii_uppercase(),
        b"xdigit" => b.is_ascii_hexdigit(),
        _ => return Err(ECTYPE),
    })
}
// Byte cursors are preserved even when one character spans several bytes.
fn character(t: &[u8], p: usize, utf: bool) -> Option<(u32, usize)> {
    let b = *t.get(p)?;
    if b < 128 || !utf {
        return Some((u32::from(b), char_advance(p, t.len(), 1)?));
    }
    let mut c = 0;
    let width = unsafe { mbtowc(&mut c, t.get(p..)?.as_ptr(), t.len() - p) };
    Some((c as u32, char_advance(p, t.len(), width)?))
}
fn valid_utf(t: &[u8]) -> bool {
    let mut at = 0;
    while at < t.len() {
        let Some((_, next)) = character(t, at, true) else {
            return false;
        };
        at = next;
    }
    true
}
unsafe fn input<'a>(
    p: *const c_char,
    cap: usize,
    utf: bool,
    compile: bool,
) -> Result<&'a [u8], i32> {
    let p = p.cast::<u8>();
    let mut len = 0;
    let mut high = false;
    while len < cap {
        let b = unsafe { p.add(len).read() };
        if b == 0 {
            let s = unsafe { core::slice::from_raw_parts(p, len) };
            // C/POSIX treats every non-NUL byte as a character, including
            // high bytes not forming UTF-8. Only the UTF locale decodes.
            if utf && high && !valid_utf(s) {
                return Err(if compile { BADPAT } else { 1 });
            }
            return Ok(s);
        }
        high |= utf && b >= 128;
        len += 1;
    }
    Err(SPACE)
}
fn equivalent(a: u32, b: u32, fold: bool) -> bool {
    a == b || fold && (unsafe { towlower(a) == towlower(b) || towupper(a) == towupper(b) })
}
fn set_match(atom: SetAtom, c: u32, fold: bool) -> bool {
    match atom {
        SetAtom::Range(a, b) => {
            regex_range(c, a, b)
                || fold
                    && unsafe { regex_range(towlower(c), a, b) || regex_range(towupper(c), a, b) }
        }
        SetAtom::Class(k) => unsafe {
            iswctype(c, k) != 0
                || fold && (iswctype(towlower(c), k) != 0 || iswctype(towupper(c), k) != 0)
        },
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Writable regex object and readable NUL-terminated pattern.
pub unsafe extern "C" fn regcomp(out: *mut Regex, pattern: *const c_char, flags: i32) -> i32 {
    let utf = unsafe { __ctype_get_mb_cur_max() } > 1;
    let p = match unsafe { input(pattern, 1024, utf, true) } {
        Ok(p) => p,
        Err(e) => return e,
    };
    let raw = unsafe { malloc(core::mem::size_of::<Compiled>()) }.cast::<Compiled>();
    if raw.is_null() {
        return SPACE;
    }
    unsafe {
        raw.write(Compiled {
            nodes: [EMPTY; N],
            used: 0,
            groups: 0,
            root: 0,
            flags,
            utf,
            sets: [SetAtom::Range(0, 0); N],
            set_used: 0,
        });
    }
    let c = unsafe { &mut *raw };
    let mut parser = Parser {
        p,
        at: 0,
        c,
        ere: flags & 1 != 0,
        depth: 0,
        closed: 0,
        nullable: 0,
    };
    match parser.expr() {
        Ok(r) if parser.peek() == 0 => {
            c.root = r;
            unsafe {
                out.write(Regex {
                    count: c.groups,
                    opaque: raw,
                    pad: [0; 4],
                    count2: c.groups,
                    pad2: 0,
                });
            }
            0
        }
        x => {
            unsafe { free(raw.cast()) };
            match x {
                Ok(_) => EPAREN,
                Err(e) => e,
            }
        }
    }
}
fn ranked(a: &[Span; G], b: &[Span; G]) -> bool {
    for (left, right) in a.iter().zip(b) {
        let l = capture_len(left.so as i64, left.eo as i64);
        let r = capture_len(right.so as i64, right.eo as i64);
        if l != r {
            return l > r;
        }
    }
    false
}
enum Task {
    Evaluate(usize),
    Close(usize),
    Again(usize, usize, usize, usize),
}
struct Continuation<'a> {
    task: Task,
    next: Option<&'a Continuation<'a>>,
}
struct Eval<'a> {
    c: &'a Compiled,
    t: &'a [u8],
    flags: i32,
    left: u32,
    best: Option<(usize, [Span; G])>,
}
impl Eval<'_> {
    fn next(
        &mut self,
        k: Option<&Continuation<'_>>,
        pos: usize,
        cap: [Span; G],
        d: u32,
    ) -> Result<(), i32> {
        self.left = spend(self.left).ok_or(SPACE)?;
        let d = spend(d).ok_or(SPACE)?;
        let Some(k) = k else {
            if self
                .best
                .as_ref()
                .is_none_or(|(i, prior)| better(pos, *i) || pos == *i && ranked(&cap, prior))
            {
                self.best = Some((pos, cap));
            }
            return Ok(());
        };
        match k.task {
            Task::Evaluate(i) => self.run(i, k.next, pos, cap, d),
            Task::Close(i) => {
                let mut c = cap;
                let slot = c.get_mut(i).ok_or(SPACE)?;
                *slot = finish(*slot, pos, self.t.len()).ok_or(SPACE)?;
                self.next(k.next, pos, c, d)
            }
            Task::Again(i, lo, hi, last) => {
                if !advances(last, pos) && lo == 0 {
                    self.next(k.next, pos, cap, d)
                } else {
                    self.repeat(i, lo, hi, k.next, pos, cap, d)
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn repeat(
        &mut self,
        i: usize,
        lo: usize,
        hi: usize,
        k: Option<&Continuation<'_>>,
        p: usize,
        c: [Span; G],
        d: u32,
    ) -> Result<(), i32> {
        if hi != 0 {
            let rest = Continuation {
                task: Task::Again(i, lo.saturating_sub(1), hi - 1, p),
                next: k,
            };
            self.run(i, Some(&rest), p, c, d)?;
        }
        if lo == 0 {
            self.next(k, p, c, d)?
        }
        Ok(())
    }
    fn run(
        &mut self,
        i: usize,
        k: Option<&Continuation<'_>>,
        p: usize,
        c: [Span; G],
        d: u32,
    ) -> Result<(), i32> {
        self.left = spend(self.left).ok_or(SPACE)?;
        let d = spend(d).ok_or(SPACE)?;
        let newline = self.c.flags & 4 != 0;
        let ch = self.t.get(p).copied();
        let fold = self.c.flags & 2 != 0;
        match *self.c.nodes.get(i).ok_or(SPACE)? {
            Node::Empty => self.next(k, p, c, d),
            Node::Start
                if (p == 0 && self.flags & 1 == 0)
                    || (newline && p > 0 && self.t.get(p - 1) == Some(&b'\n')) =>
            {
                self.next(k, p, c, d)
            }
            Node::End
                if (p == self.t.len() && self.flags & 2 == 0) || (newline && ch == Some(b'\n')) =>
            {
                self.next(k, p, c, d)
            }
            Node::Dot if ch.is_some_and(|a| !newline || a != b'\n') => {
                if let Some((_, q)) = character(self.t, p, self.c.utf) {
                    self.next(k, q, c, d)
                } else {
                    Ok(())
                }
            }
            Node::Scalar(value) => {
                if let Some((v, q)) = character(self.t, p, self.c.utf)
                    && equivalent(v, value, fold)
                {
                    self.next(k, q, c, d)
                } else {
                    Ok(())
                }
            }
            Node::WideSet(lo, hi, neg) => {
                let Some((v, q)) = character(self.t, p, self.c.utf) else {
                    return Ok(());
                };
                if (!neg || !newline || v != 10)
                    && neg
                        != self
                            .c
                            .sets
                            .get(lo..hi)
                            .ok_or(SPACE)?
                            .iter()
                            .any(|&x| set_match(x, v, fold))
                {
                    self.next(k, q, c, d)
                } else {
                    Ok(())
                }
            }
            Node::Bytes(m, neg)
                if ch.is_some_and(|a| {
                    (!neg || !newline || a != b'\n')
                        && neg
                            != (has(&m, a)
                                || self.c.flags & 2 != 0
                                    && (has(&m, a.to_ascii_lowercase())
                                        || has(&m, a.to_ascii_uppercase())))
                }) =>
            {
                self.next(k, p + 1, c, d)
            }
            Node::Backref(i) => {
                let span = c.get(i).ok_or(SPACE)?;
                let Some((lo, hi)) = extent(*span, self.t.len()) else {
                    return Ok(());
                };
                let a = self.t.get(lo..hi).ok_or(SPACE)?;
                if self.c.utf && !a.is_ascii() {
                    // Multibyte BRE captured backreferences still need a
                    // separately validated reference state machine.
                    return Err(-1);
                }
                let Some(q) = window(p, a.len(), self.t.len()) else {
                    return Ok(());
                };
                let Some(b) = self.t.get(p..q) else {
                    return Ok(());
                };
                if a == b || self.c.flags & 2 != 0 && a.eq_ignore_ascii_case(b) {
                    self.next(k, q, c, d)
                } else {
                    Ok(())
                }
            }
            Node::Seq(a, b) => {
                let x = Continuation {
                    task: Task::Evaluate(b),
                    next: k,
                };
                self.run(a, Some(&x), p, c, d)
            }
            Node::Choice(a, b) => {
                self.run(a, k, p, c, d)?;
                self.run(b, k, p, c, d)
            }
            Node::Group(a, j, last) => {
                let mut c = c;
                for previous in c.get_mut(j + 1..=last).ok_or(SPACE)? {
                    *previous = ABSENT;
                }
                *c.get_mut(j).ok_or(SPACE)? = begin(p, self.t.len()).ok_or(SPACE)?;
                let x = Continuation {
                    task: Task::Close(j),
                    next: k,
                };
                self.run(a, Some(&x), p, c, d)
            }
            Node::Rep(a, lo, hi) => self.repeat(a, lo, hi, k, p, c, d),
            _ => Ok(()),
        }
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Live compiled regex, NUL-terminated subject and writable requested matches.
pub unsafe extern "C" fn regexec(
    r: *const Regex,
    s: *const c_char,
    n: usize,
    m: *mut Span,
    eflags: i32,
) -> i32 {
    let c = unsafe { &*(*r).opaque };
    let t = match unsafe { input(s, 65536, c.utf, false) } {
        Ok(t) => t,
        Err(e) => return e,
    };
    let mut e = Eval {
        c,
        t,
        flags: eflags,
        left: 200000,
        best: None,
    };
    let mut start = 0;
    loop {
        if let Err(code) = e.run(c.root, None, start, [ABSENT; G], 128) {
            return code;
        }
        if let Some((end, mut cap)) = e.best {
            if c.flags & 8 == 0 {
                let Some(full) = match_span(start, end, t.len()) else {
                    return SPACE;
                };
                if let Some(x) = cap.first_mut() {
                    *x = full;
                }
                if !unsafe { publish(&cap, t, n, m, c.utf) }.0 {
                    return SPACE;
                }
            }
            return 0;
        }
        match character(t, start, c.utf) {
            Some((_, next)) => start = next,
            None => break,
        }
    }
    1
}
#[unsafe(no_mangle)]
/// # Safety
/// Exclusively held regex compiled by this implementation.
pub unsafe extern "C" fn regfree(r: *mut Regex) {
    let p = unsafe { (*r).opaque };
    unsafe {
        free(p.cast());
        (*r).opaque = ptr::null_mut();
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Writable output for nonzero capacity.
pub unsafe extern "C" fn regerror(code: i32, _r: *const Regex, b: *mut c_char, n: usize) -> usize {
    let s: &[u8] = match code {
        0 => b"No error",
        1 => b"No match",
        BADPAT => b"Invalid regexp",
        ECOLLATE => b"Unknown collating element",
        ECTYPE => b"Unknown character class name",
        EESCAPE => b"Trailing backslash",
        ESUBREG => b"Invalid back reference",
        EBRACK => b"Missing ']'",
        EPAREN => b"Missing ')'",
        EBRACE => b"Missing '}'",
        BADBR => b"Invalid contents of {}",
        ERANGE => b"Invalid character range",
        SPACE => b"Out of memory",
        BADRPT => b"Repetition not preceded by valid expression",
        _ => b"Unknown error",
    };
    if n != 0 {
        let len = take_result_len(s.len(), n);
        unsafe {
            ptr::copy_nonoverlapping(s.as_ptr(), b.cast(), len);
            b.add(len).write(0);
        }
    }
    s.len() + 1
}
