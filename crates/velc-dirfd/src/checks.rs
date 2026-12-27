use vstd::prelude::*;
verus! {
pub const EINVAL: i32 = 22;
pub const EBADF: i32 = 9;
pub const ENOSYS: i32 = 38;
pub const EBUSY: i32 = 16;
pub const EIO: i32 = 5;
pub const ENOENT: i32 = 2;
pub const ENOTDIR: i32 = 20;
pub const EOPNOTSUPP: i32 = 95;
pub const DIR_CAP: usize = 2048;
pub const HEADER: usize = 19;
pub const ERR_START: usize = usize::MAX - 4094;
pub const O_CLOEXEC: i32 = 0x80000;

#[inline(always)]
pub fn raw_errno(r: usize) -> (e: i32)
    ensures if r >= ERR_START { 1 <= e <= 4095 && r as int + e as int == usize::MAX as int + 1 } else { e == 0 }
{
    if r >= ERR_START { (usize::MAX - r + 1) as i32 } else { 0 }
}

#[inline(always)]
pub fn clamp_dent_size(n: usize) -> (r: usize)
    ensures r <= i32::MAX as usize, r == if n > i32::MAX as usize { i32::MAX as usize } else { n },
{
    if n > i32::MAX as usize { i32::MAX as usize } else { n }
}

pub enum DupRoute { Reject, Old, New }
#[inline(always)]
pub fn dup_route(from: i32, to: i32, flags: i32) -> (r: DupRoute)
    ensures
        matches!(r,DupRoute::Reject) <==> from == to,
        matches!(r,DupRoute::Old) <==> from != to && flags == 0,
        matches!(r,DupRoute::New) <==> from != to && flags != 0,
{
    if from == to { DupRoute::Reject }
    else if flags == 0 { DupRoute::Old }
    else { DupRoute::New }
}

#[inline(always)]
pub fn dup_legacy_flags(flags: i32) -> (ok: bool)
    ensures ok <==> flags & !O_CLOEXEC == 0,
{
    flags & !O_CLOEXEC == 0
}

#[inline(always)]
pub fn mode_is_dir(m: u32) -> (r: bool)
    ensures r <==> m & 0xf000 == 0x4000,
{ m & 0xf000 == 0x4000 }

#[inline(always)]
pub fn mode_is_link(m: u32) -> (r: bool)
    ensures r <==> m & 0xf000 == 0xa000,
{ m & 0xf000 == 0xa000 }

#[inline(always)]
pub fn fifo_mode(m: u32) -> (r: u32)
    ensures r == m | 0x1000,
{ m | 0x1000 }

pub enum Fetch { Eof, Error(i32), Filled(usize) }
#[inline(always)]
pub fn fetch(r: usize) -> (status: Fetch)
    ensures
        matches!(status, Fetch::Eof) <==> r == 0 || r >= ERR_START && r as int + ENOENT as int == usize::MAX as int + 1,
        match status {
            Fetch::Filled(n) => r == n && 0 < n <= DIR_CAP,
            Fetch::Error(e) => e > 0,
            Fetch::Eof => true,
        },
{
    let e = raw_errno(r);
    if r == 0 || e == ENOENT { Fetch::Eof }
    else if e > 0 { Fetch::Error(e) }
    else if r <= DIR_CAP { Fetch::Filled(r) }
    else { Fetch::Error(EIO) }
}

pub struct Record {
    pub next: usize,
    pub len: usize,
    pub off_at: usize,
}

#[inline(always)]
pub fn little_u16(a: u8,b: u8) -> (r: usize)
    ensures r as int == a as int + 256 * b as int, r <= 65535,
{
    a as usize + 256 * b as usize
}

/// The eight bytes from `at` on as a number.
#[inline(always)]
pub fn little_i64(b: &[u8], at: usize) -> i64
    requires at + 8 <= b.len(),
{
    let low = b[at] as u64 | (b[at + 1] as u64) << 8 | (b[at + 2] as u64) << 16 | (b[at + 3] as u64) << 24;
    let high = b[at + 4] as u64 | (b[at + 5] as u64) << 8 | (b[at + 6] as u64) << 16 | (b[at + 7] as u64) << 24;
    (low | high << 32) as i64
}

/// The buffer of a stream. An entry is a `struct dirent` in place, so it is aligned.
#[repr(C, align(8))]
pub struct Buffer(pub [u8; DIR_CAP]);

/// The `n` bytes at `at` are an entry: a `struct dirent` at a multiple of its alignment, which
/// has its own length and a name of some characters that ends in it.
pub open spec fn entry(buf: Seq<u8>, at: int, n: int) -> bool {
    &&& 0 <= at && at % 8 == 0 && HEADER < n && n % 8 == 0 && at + n <= buf.len()
    &&& n == buf[at + 16] as int + 256 * buf[at + 17] as int
    &&& buf[at + HEADER] != 0
    &&& exists|i: int| at + HEADER < i < at + n && #[trigger] buf[i] == 0
}

#[allow(clippy::manual_is_multiple_of)] // Keep mathematical alignment expressions visible to Verus.
pub fn record(buf: &[u8], cursor: usize, filled: usize) -> (r: Option<Record>)
    ensures match r {
        Some(p) => filled <= buf.len() && entry(buf@, cursor as int, p.len as int) && p.len <= DIR_CAP
            && p.off_at as int == cursor as int + 8 && p.off_at as int + 8 <= p.next as int
            && p.next as int == cursor as int + p.len as int && p.next <= filled && p.next % 8 == 0,
        None => true,
    },
{
    if filled > buf.len() || cursor >= filled || cursor % 8 != 0 || filled - cursor <= HEADER {
        return None;
    }
    let lo = cursor + 16;
    let hi = cursor + 17;
    if hi >= buf.len() || lo >= buf.len() { return None; }
    let len = little_u16(buf[lo],buf[hi]);
    if len <= HEADER || len > DIR_CAP || len % 8 != 0 || len > filled - cursor {
        return None;
    }
    let next = cursor + len;
    proof {
        vstd::arithmetic::div_mod::lemma_add_mod_noop(cursor as int,len as int,8int);
        assert(next % 8 == 0);
    }
    let name_at = cursor + HEADER;
    let off_at = cursor + 8;
    let mut p = name_at;
    while p < next && p < buf.len()
        invariant name_at <= p <= next <= filled <= buf.len(),
            cursor % 8 == 0, next % 8 == 0, len % 8 == 0,
            lo as int == cursor as int + 16, hi as int == cursor as int + 17,
            hi < filled, lo < filled, len as int == buf[lo as int] as int + 256 * buf[hi as int] as int,
            HEADER < len <= DIR_CAP,
            next as int == cursor as int + len as int,
            off_at as int == cursor as int + 8, name_at as int == cursor as int + HEADER,
            forall|i:int| name_at <= i < p ==> #[trigger] buf[i] != 0,
        decreases next - p,
    {
        if buf[p] == 0 {
            if p == name_at { return None; }
            return Some(Record { next, len, off_at });
        }
        p += 1;
    }
    None
}

pub struct ActiveBuffer { pub cursor: usize, pub filled: usize }
pub enum Cursor { Refill, Use(ActiveBuffer), Corrupt }

#[inline(always)]
#[allow(clippy::manual_is_multiple_of)]
pub fn cursor_plan(pos: i32, end: i32) -> (r: Cursor)
    ensures match r {
        Cursor::Refill => 0 <= pos == end <= DIR_CAP && pos % 8 == 0,
        Cursor::Use(b) => b.cursor as int == pos as int && b.filled as int == end as int
            && b.cursor < b.filled <= DIR_CAP && b.cursor % 8 == 0,
        Cursor::Corrupt => !(0 <= pos <= end <= DIR_CAP && pos % 8 == 0),
    },
{
    if pos < 0 || end < pos || end > DIR_CAP as i32 || pos % 8 != 0 {
        return Cursor::Corrupt;
    }
    if pos == end { Cursor::Refill }
    else { Cursor::Use(ActiveBuffer { cursor:pos as usize, filled:end as usize }) }
}

}
