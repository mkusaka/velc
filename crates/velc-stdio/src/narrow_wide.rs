//! Format a wide C argument as multibyte bytes into narrow printf sinks.
use super::{__errno_location, EINVAL, EOVERFLOW, Out, Res, Spec};
use crate::format_grammar::{L, LEFT, PLAIN};
use vstd::prelude::*;

verus! {
pub(super) fn route(conv:u8,len:u8)->(r:u8)
    ensures r<=2,
        (r==1)==(conv==b'c'&&len==L||conv==b'C'&&len==PLAIN),
        (r==2)==(conv==b's'&&len==L||conv==b'S'&&len==PLAIN),
{
    if conv==b'c'&&len==L||conv==b'C'&&len==PLAIN {1}
    else if conv==b's'&&len==L||conv==b'S'&&len==PLAIN {2}
    else {0}
}

// Stop before an unrepresentable partial encoding. Overflow of the overall
// C int result is checked separately from a precision that stops normally.
enum Projection {
    Stop,
    Overflow,
    Next(usize,usize),
}
fn project(bytes:usize,count:usize,n:usize,limit:usize)->(r:Projection)
    requires count<=bytes<=2147483647,bytes<=limit,1<=n<=4,
    ensures match r {
        Projection::Stop => bytes as int+n>limit,
        Projection::Overflow => 2147483647<bytes as int+n<=limit,
        Projection::Next(next,chars) => {
            &&& next as int==bytes as int+n
            &&& chars as int==count as int+1
            &&& chars<=next<=2147483647
            &&& next<=limit
        },
    },
{
    if limit-bytes<n {Projection::Stop}
    else if 2147483647usize-bytes<n {Projection::Overflow}
    else {Projection::Next(bytes+n,count+1)}
}

#[allow(clippy::manual_range_contains)]
fn ascii_byte(c:i32)->(r:Option<u8>)
    ensures r.is_some()==(0<=c<128),r.is_some() ==> r.unwrap()==c,
{ if 0<=c && c<128 {Some(c as u8)}else{None} }

fn fits(width:usize,content:usize,prior:usize)->(r:bool)
    requires prior<=2147483647,
    ensures r==(width as int+prior<=2147483647&&content as int+prior<=2147483647),
{
    let avail=2147483647usize-prior;
    width<=avail&&content<=avail
}

fn length(n:i32)->(r:Option<usize>)
    ensures r.is_some()==(1<=n<=4),r.is_some() ==> r.unwrap()==n,
{
    if n==1||n==2||n==3||n==4 {Some(n as usize)} else {None}
}

fn can_read(bytes:usize,limit:usize)->(r:bool)
    ensures r==(bytes<limit),
{bytes<limit}
}

unsafe extern "C" {
    fn wctomb(dst: *mut u8, wc: i32) -> i32;
}

const EILSEQ: i32 = 84;
fn encoded(wc: i32) -> Result<([u8; 4], usize), i32> {
    if let Some(b) = ascii_byte(wc) {
        return Ok(([b, 0, 0, 0], 1));
    }
    let mut data = [0u8; 4];
    let n = unsafe { wctomb(data.as_mut_ptr(), wc) };
    if n < 0 {
        return Err(unsafe { *__errno_location() });
    }
    Ok((data, length(n).ok_or(EILSEQ)?))
}

pub(super) fn character(sp: &Spec, out: &mut Out<'_>, wc: i32) -> Res {
    let (data, n) = encoded(wc)?;
    if !fits(sp.width, n, out.len) {
        return Err(EOVERFLOW);
    }
    // %lc of a zero wchar emits one NUL byte, not an empty string.
    sp.pad_word(out, data.as_ptr(), n)
}

pub(super) fn string(sp: &Spec, out: &mut Out<'_>, mut s: *const i32) -> Res {
    let limit = sp.prec.unwrap_or(usize::MAX);
    if s.is_null() && limit != 0 {
        return Err(EINVAL);
    }
    let mut bytes = 0;
    let mut count = 0;
    // Measure the whole accepted field before writing padding or bytes.
    // A precision ending exactly at a codepoint boundary must not touch
    // a subsequent scalar (or even require it to be mapped).
    while can_read(bytes, limit) {
        let c = unsafe { s.add(count).read() };
        if c == 0 {
            break;
        }
        let (_, n) = encoded(c)?;
        match project(bytes, count, n, limit) {
            Projection::Stop => break,
            Projection::Overflow => return Err(EOVERFLOW),
            Projection::Next(next, chars) => {
                bytes = next;
                count = chars;
            }
        }
    }
    if !fits(sp.width, bytes, out.len) {
        return Err(EOVERFLOW);
    }
    let pad = sp.width.saturating_sub(bytes);
    if sp.flags & LEFT == 0 {
        out.repeat(b' ', pad)?;
    }
    for _ in 0..count {
        let c = unsafe { s.read() };
        let (data, n) = encoded(c)?;
        out.part(data.as_ptr(), n)?;
        s = unsafe { s.add(1) };
    }
    if sp.flags & LEFT != 0 {
        out.repeat(b' ', pad)?;
    }
    Ok(())
}
