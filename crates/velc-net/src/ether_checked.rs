use vstd::prelude::*;

verus! {
#[inline(always)]
pub fn octet(n: u64) -> (ret: Option<u8>)
    ensures match ret {
        Some(x) => x as u64 == n && n <= 255,
        None => n > 255,
    },
{
    if n <= 255 { Some(n as u8) } else { None }
}

#[inline(always)]
fn upper(n: u8) -> (ret: u8)
    requires n < 16,
    ensures
        ret == if n < 10 { b'0' + n } else { b'A' + (n - 10) },
        b'0' <= ret <= b'9' || b'A' <= ret <= b'F',
{
    if n < 10 { b'0' + n } else { b'A' + (n - 10) }
}

#[inline(always)]
pub fn hex_pair(n: u8) -> (p: (u8, u8))
    ensures
        (b'0' <= p.0 <= b'9' || b'A' <= p.0 <= b'F'),
        (b'0' <= p.1 <= b'9' || b'A' <= p.1 <= b'F'),
        16 * (if p.0 <= b'9' { p.0 - b'0' } else { p.0 - b'A' + 10 }) as int
          + (if p.1 <= b'9' { p.1 - b'0' } else { p.1 - b'A' + 10 }) as int == n,
{
    (upper(n / 16), upper(n % 16))
}

#[inline(always)]
pub fn field_offset(i: usize) -> (p: Option<usize>)
    ensures match p {
        Some(q) => i < 6 && q == 3 * i && q + 2 < 18 && (i == 0 || q > 0),
        None => i >= 6,
    },
{
    if i < 6 { Some(3 * i) } else { None }
}

#[inline(always)]
pub fn valid_delim(i: usize, byte: u8) -> (ok: bool)
    ensures ok <==> i == 0 || byte == b':',
{
    i == 0 || byte == b':'
}

#[inline(always)]
pub fn end_ok(byte: u8) -> (ok: bool)
    ensures ok <==> byte == 0,
{
    byte == 0
}

}
