//! The paths of files: `$ORIGIN` in a search path, and a name in a directory.
use super::shelf::Shelf;
use vstd::prelude::*;

verus! {

/// `needle` is in `text` from byte `i` on.
pub open spec fn found(text: Seq<u8>, i: int, needle: Seq<u8>) -> bool {
    i + needle.len() <= text.len() && text.subrange(i, i + needle.len()) == needle
}

fn at(text: &[u8], i: usize, needle: &[u8]) -> (r: bool)
    requires i <= text@.len(),
    ensures r == found(text@, i as int, needle@),
{
    if needle.len() > text.len() - i { return false; }
    let mut k: usize = 0;
    while k < needle.len()
        invariant
            k <= needle.len(), i + needle.len() <= text.len(),
            forall|j: int| 0 <= j < k ==> #[trigger] text@[i + j] == needle@[j],
        decreases needle.len() - k,
    {
        // The compiler does not see that the first condition is never true.
        if i + k >= text.len() || text[i + k] != needle[k] {
            proof { assert(text@.subrange(i as int, i + needle@.len())[k as int] != needle@[k as int]); }
            return false;
        }
        k += 1;
    }
    proof {
        let here = text@.subrange(i as int, i + needle@.len());
        assert forall|j: int| 0 <= j < needle@.len() implies #[trigger] here[j] == needle@[j] by { assert(text@[i + j] == needle@[j]); }
        assert(here =~= needle@);
    }
    true
}

pub open spec fn plain() -> Seq<u8> { seq![36u8, 79, 82, 73, 71, 73, 78] }

pub open spec fn braced() -> Seq<u8> { seq![36u8, 123, 79, 82, 73, 71, 73, 78, 125] }

/// Bytes of `$ORIGIN` or `${ORIGIN}` at byte `i`, or zero.
pub open spec fn token_at(text: Seq<u8>, i: int) -> int {
    if found(text, i, plain()) { 7 } else if found(text, i, braced()) { 9 } else { 0 }
}

fn token(text: &[u8], i: usize) -> (r: usize)
    requires i <= text@.len(),
    ensures r == token_at(text@, i as int), i + r <= text@.len(),
{
    let (short, long) = ([36u8, 79, 82, 73, 71, 73, 78], [36u8, 123, 79, 82, 73, 71, 73, 78, 125]);
    proof { assert(short@ =~= plain()); assert(long@ =~= braced()); }
    if at(text, i, &short) { 7 } else if at(text, i, &long) { 9 } else { 0 }
}

/// How many tokens a path has. None if it has another `$`.
pub fn tokens(text: &[u8]) -> (r: Option<usize>)
    ensures
        r is Some <==> forall|i: int| 0 <= i < text@.len() && #[trigger] text@[i] == 36 ==> token_at(text@, i) != 0,
        r matches Some(n) ==> n <= text@.len(),
{
    let mut n: usize = 0;
    let mut i: usize = 0;
    while i < text.len()
        invariant
            n <= i <= text.len(),
            forall|j: int| 0 <= j < i && #[trigger] text@[j] == 36 ==> token_at(text@, j) != 0,
        decreases text.len() - i,
    {
        if text[i] == b'$' {
            if token(text, i) == 0 { return None; }
            n += 1;
        }
        i += 1;
    }
    Some(n)
}

/// The path from byte `i` on, with the directory in place of each token.
pub open spec fn expanded(text: Seq<u8>, i: int, origin: Seq<u8>) -> Seq<u8>
    decreases text.len() - i,
{
    if i < 0 || i >= text.len() {
        Seq::empty()
    } else if token_at(text, i) > 0 {
        origin + expanded(text, i + token_at(text, i), origin)
    } else {
        seq![text[i]] + expanded(text, i + 1, origin)
    }
}

/// Append the expanded path and a zero byte. False if there is no room.
pub fn expand(text: &[u8], origin: &[u8], out: &mut Shelf<u8>) -> (r: bool)
    ensures r ==> final(out).list() == old(out).list() + expanded(text@, 0, origin@) + seq![0u8],
{
    let mut i: usize = 0;
    let ghost whole = old(out).list() + expanded(text@, 0, origin@);
    proof { assert(out.list() + expanded(text@, 0, origin@) =~= whole); }
    while i < text.len()
        invariant i <= text.len(), out.list() + expanded(text@, i as int, origin@) == whole,
        decreases text.len() - i,
    {
        let ghost before = out.list();
        let n = if text[i] == b'$' { token(text, i) } else { 0 };
        proof {
            if text@[i as int] != 36 {
                if found(text@, i as int, plain()) { assert(text@.subrange(i as int, i + 7)[0] == 36); }
                if found(text@, i as int, braced()) { assert(text@.subrange(i as int, i + 9)[0] == 36); }
            }
            assert(n == token_at(text@, i as int));
        }
        if n > 0 {
            if !out.extend(origin) { return false; }
            proof {
                assert(out.list() + expanded(text@, i + n, origin@)
                    =~= before + (origin@ + expanded(text@, i + n, origin@)));
            }
            i += n;
        } else {
            if !out.push(text[i]) { return false; }
            proof {
                assert(out.list() + expanded(text@, i + 1, origin@)
                    =~= before + (seq![text@[i as int]] + expanded(text@, i + 1, origin@)));
            }
            i += 1;
        }
    }
    proof { assert(out.list() =~= whole); }
    if !out.push(0) { return false; }
    proof { assert(out.list() =~= whole + seq![0u8]); }
    true
}

/// Store the bytes from byte `at` on.
fn copy(out: &mut [u8], at: usize, from: &[u8])
    requires at + from@.len() <= old(out)@.len(),
    ensures
        final(out)@.len() == old(out)@.len(),
        forall|j: int| 0 <= j < old(out)@.len() ==> #[trigger] final(out)@[j]
            == if at <= j < at + from@.len() { from@[j - at] } else { old(out)@[j] },
{
    let mut i: usize = 0;
    while i < out.len() && i < from.len()
        invariant
            i <= from@.len(), at + from@.len() <= out@.len(), out@.len() == old(out)@.len(),
            forall|j: int| 0 <= j < out@.len() ==> #[trigger] out@[j]
                == if at <= j < at + i { from@[j - at] } else { old(out)@[j] },
        decreases from.len() - i,
    {
        // The compiler does not see that this is always true.
        if at < out.len() - i { out[at + i] = from[i]; }
        i += 1;
    }
}

/// The path of `name` in a directory, with the zero byte behind it.
pub open spec fn joined(dir: Seq<u8>, name: Seq<u8>) -> Seq<u8> {
    dir + seq![47u8] + name + seq![0u8]
}

/// Store the path of `name` in a directory. The length of the path, or none if
/// there is no room for it and a zero byte.
pub fn join(dir: &[u8], name: &[u8], out: &mut [u8]) -> (r: Option<usize>)
    ensures
        final(out)@.len() == old(out)@.len(),
        r is Some <==> joined(dir@, name@).len() <= old(out)@.len(),
        r matches Some(n) ==> n + 1 == joined(dir@, name@).len()
            && final(out)@.take(n + 1) == joined(dir@, name@),
{
    let room = out.len();
    if dir.len() >= room || name.len() >= room - dir.len() - 1 { return None; }
    let from = dir.len() + 1;
    let n = from + name.len();
    let (slash, zero) = ([47u8], [0u8]);
    copy(out, 0, dir);
    copy(out, dir.len(), &slash);
    copy(out, from, name);
    copy(out, n, &zero);
    proof {
        assert(slash@[0] == 47 && zero@[0] == 0);
        let all = joined(dir@, name@);
        assert forall|j: int| 0 <= j <= n implies #[trigger] out@[j] == all[j] by {
            if j < dir@.len() { assert(all[j] == dir@[j]); }
            else if j == dir@.len() {}
            else if j < n { assert(all[j] == name@[j - from]); }
        }
        assert(out@.take(n + 1) =~= all);
    }
    Some(n)
}

/// A C string in a buffer.
#[allow(dead_code)] // The ghost field.
pub struct Path<'a> {
    bytes: &'a [u8],
    n: Ghost<int>,
}

impl<'a> Path<'a> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        0 <= self.n@ < self.bytes@.len() && self.bytes@[self.n@] == 0
    }

    pub closed spec fn whole(self) -> Seq<u8> {
        self.bytes@
    }

    /// The buffer, if byte `n` of it is zero.
    pub fn new(bytes: &'a [u8], n: usize) -> (r: Option<Self>)
        ensures
            r is Some <==> n < bytes@.len() && bytes@[n as int] == 0,
            r matches Some(p) ==> p.whole() == bytes@,
    {
        if n < bytes.len() && bytes[n] == 0 { Some(Self { bytes, n: Ghost(n as int) }) } else { None }
    }

    /// The buffer. A zero byte is in it.
    pub fn bytes(&self) -> (r: &'a [u8])
        ensures r@ == self.whole(), r@.contains(0u8),
    {
        proof { use_type_invariant(self); }
        self.bytes
    }
}

/// Where the last slash is.
pub fn last_slash(text: &[u8]) -> (r: Option<usize>)
    ensures match r {
        Some(at) => at < text@.len() && text@[at as int] == 47
            && forall|j: int| at < j < text@.len() ==> #[trigger] text@[j] != 47,
        None => forall|j: int| 0 <= j < text@.len() ==> #[trigger] text@[j] != 47,
    },
{
    let mut i = text.len();
    while i > 0
        invariant i <= text.len(), forall|j: int| i <= j < text@.len() ==> #[trigger] text@[j] != 47,
        decreases i,
    {
        i -= 1;
        if text[i] == b'/' { return Some(i); }
    }
    None
}

}
