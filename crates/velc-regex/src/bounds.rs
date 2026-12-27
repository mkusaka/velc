//! Verified index, range and ordering helpers of the engine.
use vstd::prelude::*;
verus! {
/// The new capacity of a buffer that must hold `need` elements.
pub fn grown(cap: usize, need: usize, limit: usize) -> (r: Option<usize>)
    ensures
        r.is_some() == (need <= limit),
        r.is_some() ==> need <= r.unwrap() <= limit,
        r.is_some() && cap <= limit / 2 ==> r.unwrap() >= 2 * cap,
    opens_invariants none
    no_unwind
{
    if need > limit {
        return None;
    }
    let mut new = if cap > limit / 2 { limit } else { cap * 2 };
    if new < 8 {
        new = if limit < 8 { limit } else { 8 };
    }
    Some(if new < need { need } else { new })
}

/// The end of the `k` elements from `p` on, if they lie in `n`.
pub fn window(p: usize, k: usize, n: usize) -> (r: Option<usize>)
    ensures
        r.is_some() == (p + k <= n),
        r.is_some() ==> p <= r.unwrap() <= n && r.unwrap() == p + k,
{
    if p > n || k > n - p {
        return None;
    }
    Some(p + k)
}

/// The end of a character of `w` bytes at `p`.
pub fn char_advance(p: usize, cap: usize, w: i32) -> (r: Option<usize>)
    requires p <= cap,
    ensures match r {
        Some(q) => p < q <= cap && q == p + w && 1 <= w <= 4,
        None => w < 1 || w > 4 || w > cap - p,
    },
{
    if !(1..=4).contains(&w) || w as usize > cap - p { None } else { Some(p + w as usize) }
}

pub fn regex_range(x: u32, a: u32, b: u32) -> (r: bool)
    ensures r == (a <= x <= b),
{
    a <= x && x <= b
}

/// One more digit of a repeat count, or `None` above `RE_DUP_MAX`.
pub fn accum(old: u32, d: u32) -> (r: Option<u32>)
    requires old <= 255, d < 10,
    ensures
        r.is_some() == (old * 10 + d <= 255),
        r.is_some() ==> r.unwrap() == old * 10 + d,
{
    let n = old * 10 + d;
    if n <= 255 { Some(n) } else { None }
}

/// The length of a message that is cut to fit `n` bytes with its terminator.
pub fn take_result_len(l: usize, n: usize) -> (r: usize)
    ensures r <= l, n > 0 ==> r < n, n > 0 ==> (r == l || r + 1 == n),
{
    if n == 0 { 0 } else if l < n { l } else { n - 1 }
}

/// One step of negating sorted ranges. `next` is the first code point that is
/// not decided yet; the result is the gap before `[min, max]`, if any, and the
/// new `next`.
pub fn gap(next: i32, min: i32, max: i32) -> (r: (Option<(i32, i32)>, i32))
    requires 0 <= next, 0 <= min <= max < i32::MAX,
    ensures
        r.1 > max, r.1 >= next, r.1 == max + 1 || r.1 == next,
        r.0.is_some() == (next < min),
        r.0.is_some() ==> r.0.unwrap().0 == next && r.0.unwrap().1 == min - 1,
        // Every code point below the new `next` is in the gap, in the range,
        // or was already decided.
        forall|c: int| next <= c < r.1 ==>
            (min <= c <= max) != (r.0.is_some() && #[trigger] in_gap(r.0.unwrap(), c)),
{
    if next < min {
        (Some((next, min - 1)), max + 1)
    } else if max + 1 > next {
        (None, max + 1)
    } else {
        (None, next)
    }
}

pub open spec fn in_gap(g: (i32, i32), c: int) -> bool {
    g.0 <= c <= g.1
}

/// The first child of heap element `i` when it is among `n` elements.
pub fn child(i: usize, n: usize) -> (r: Option<usize>)
    ensures
        r.is_some() == (2 * i + 1 < n),
        r.is_some() ==> r.unwrap() == 2 * i + 1,
{
    if n > 0 && i < n / 2 { Some(2 * i + 1) } else { None }
}

/// Element `k` decides the order of two tag vectors: they agree before it.
pub open spec fn decides(a: Seq<isize>, b: Seq<isize>, k: int) -> bool {
    a[k] != b[k] && forall|j: int| 0 <= j < k ==> a[j] == b[j]
}

pub open spec fn shortest(a: nat, b: nat, c: nat) -> nat {
    if a <= b && a <= c { a } else if b <= c { b } else { c }
}

/// Whether the path with tags `a` is preferred over the one with tags `b`.
/// The first tag that differs decides; `maximize` gives its direction.
pub fn wins(a: &[isize], b: &[isize], maximize: &[bool]) -> (r: bool)
    ensures r == exists|k: int|
        0 <= k < shortest(a@.len(), b@.len(), maximize@.len())
        && #[trigger] decides(a@, b@, k)
        && if maximize@[k] { a@[k] > b@[k] } else { a@[k] < b@[k] },
{
    let mut i: usize = 0;
    while i < a.len() && i < b.len() && i < maximize.len()
        invariant
            i <= a@.len(), i <= b@.len(), i <= maximize@.len(),
            forall|j: int| 0 <= j < i ==> a@[j] == b@[j],
        decreases a@.len() - i,
    {
        let (Some(&x), Some(&y), Some(&up)) = (a.get(i), b.get(i), maximize.get(i)) else {
            proof { assert(false); }
            return false;
        };
        if x != y {
            proof { assert(decides(a@, b@, i as int)); }
            return if up { x > y } else { x < y };
        }
        i += 1;
    }
    false
}
}
