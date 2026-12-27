//! The method of `$5$` and `$6$`, included by path in the units of SHA-256 and SHA-512. The
//! root of the unit has the hash function and what differs in the text. Procedure from the
//! public-domain `crypt_sha256.c` and `crypt_sha512.c` of musl 1.2.6.
use crate::caller::{Room, Text, at_mut, head, limited, tail};
#[cfg(verus_keep_ghost)]
use crate::common::result;
use crate::common::{Line, failed};
use crate::errno::set_errno;
use crate::{LAST, MARK, PLACES, ROOM, SIZE, Sha, TEST_HASH, last};
use vstd::prelude::*;

verus! {

const KEY_MAX: usize = 256;
const SALT_MAX: usize = 16;
const ROUNDS: u32 = 5000;
const ROUNDS_MIN: u32 = 1000;
const ROUNDS_MAX: u32 = 9_999_999;
/// `rounds=`.
const WORD: [u8; 7] = [114, 111, 117, 110, 100, 115, 61];
const TEST_KEY: [u8; 17] = *b"Xy01@#\x01\x02\x80\x7f\xff\r\n\x81\t !";
const TEST_SALT: [u8; 13] = *b"abc0123456789";

/// How many decimal digits there are at the start.
spec fn run(s: Seq<u8>) -> int
    decreases s.len(),
{
    if s.len() == 0 || !(48 <= s[0] <= 57) { 0 } else { 1 + run(s.skip(1)) }
}

/// The number that decimal digits say.
spec fn worth(s: Seq<u8>) -> int
    decreases s.len(),
{
    if s.len() == 0 { 0 } else { worth(s.drop_last()) * 10 + (s.last() - 48) }
}

/// How many characters come before the first `$`, but at most `most`.
spec fn upto(s: Seq<u8>, most: int) -> int
    decreases s.len(),
{
    if most <= 0 || s.len() == 0 || s[0] == 36 { 0 } else { 1 + upto(s.skip(1), most - 1) }
}

/// A newline or a colon, which would break a line of the password file.
spec fn harmful(c: u8) -> bool {
    c == 10 || c == 58
}

/// The salt at the start of `s`: up to 16 characters, none of them harmful.
spec fn salted(rounds: int, explicit: bool, s: Seq<u8>) -> Option<(int, bool, Seq<u8>)> {
    let salt = s.take(upto(s, 16));
    if exists|i: int| 0 <= i < salt.len() && harmful(#[trigger] salt[i]) { None } else { Some((rounds, explicit, salt)) }
}

/// What musl reads from a setting: the rounds, whether they were given, and the salt.
/// `rounds=` needs a digit first and a `$` behind the digits. Less than 1000 is 1000, and more
/// than 9999999 is refused.
spec fn parsed(setting: Seq<u8>) -> Option<(int, bool, Seq<u8>)> {
    let s = setting.skip(3);
    let t = s.skip(7);
    let n = run(t);
    let said = worth(t.take(n));
    if !seq![36u8, MARK, 36u8].is_prefix_of(setting) {
        None
    } else if !WORD@.is_prefix_of(s) {
        salted(5000, false, s)
    } else if n == 0 || n == t.len() || t[n] != 36 || said > 9_999_999 {
        None
    } else {
        salted(if said < 1000 { 1000 } else { said }, true, t.skip(n + 1))
    }
}

/// The text before the digits of the hash.
spec fn front(p: (int, bool, Seq<u8>)) -> Seq<u8> {
    let mark = seq![36u8, MARK, 36u8];
    let told = if p.1 { (mark + WORD@ + decimal(p.0)).push(36) } else { mark };
    (told + p.2).push(36)
}

/// How many digits a hash has.
spec fn count() -> int {
    4 * PLACES.len() + LAST
}

/// A number as text.
spec fn decimal(n: int) -> Seq<u8>
    decreases n,
{
    if n < 10 { seq![(48 + n) as u8] } else { decimal(n / 10).push((48 + n % 10) as u8) }
}

/// The first number with more than `i` digits.
spec fn limit(i: int) -> int
    decreases i,
{
    if i <= 0 { 1 } else { 10 * limit(i - 1) }
}

impl<const N: usize> Line<N> {
    /// Appends a number of at most 7 digits.
    #[inline(always)]
    fn number(&mut self, n: u32)
        requires old(self).wf(), n <= 9_999_999, old(self).used + 7 <= N,
        ensures
            final(self).wf(), old(self).used < final(self).used <= old(self).used + 7,
            final(self).text() == old(self).text() + decimal(n as int),
    {
        let mut left = n;
        let mut tmp = [0u8; 7];
        let mut i = 7usize;
        proof { reveal_with_fuel(limit, 8); }
        assert(tmp@.skip(7) =~= Seq::<u8>::empty());
        loop
            invariant_except_break
                0 < i <= 7, left < limit(i as int), decimal(n as int) =~= decimal(left as int) + tmp@.skip(i as int),
            ensures i < 7, decimal(n as int) =~= tmp@.skip(i as int),
            decreases i,
        {
            i -= 1;
            let ghost before = tmp@;
            *at_mut(&mut tmp, i) = b'0' + (left % 10) as u8;
            proof {
                assert(tmp@.skip(i as int) =~= seq![tmp@[i as int]] + before.skip(i + 1));
            }
            if left < 10 {
                break;
            }
            left /= 10;
            proof { reveal_with_fuel(limit, 2); }
        }
        self.append(tail(&tmp, i));
    }
}

struct Setting<'a> {
    rounds: u32,
    explicit: bool,
    salt: &'a [u8],
}

impl<'a> Setting<'a> {
    spec fn wf(self) -> bool {
        self.rounds <= 9_999_999 && self.salt.len() <= 16
    }

    spec fn parts(self) -> (int, bool, Seq<u8>) {
        (self.rounds as int, self.explicit, self.salt@)
    }
}

/// `ERANGE`, which `strtoul` leaves in musl.
#[cold]
fn out_of_range() {
    set_errno(34)
}

/// Whether the text begins with this.
#[inline(always)]
fn begins(text: &Text<u8>, with: &[u8]) -> (r: bool)
    requires forall|i: int| 0 <= i < with.len() ==> #[trigger] with@[i] != 0,
    ensures r == with@.is_prefix_of(text.rest()),
{
    let mut i = 0;
    while i < with.len()
        invariant
            i <= with.len(), i <= text.rest().len(),
            forall|j: int| 0 <= j < i ==> text.rest()[j] == #[trigger] with@[j],
            forall|j: int| 0 <= j < with.len() ==> #[trigger] with@[j] != 0,
        decreases with.len() - i,
    {
        if text.char_at(i) != with[i] {
            proof {
                if with@.is_prefix_of(text.rest()) {
                    assert(text.rest().take(with.len() as int)[i as int] == with@[i as int]);
                }
            }
            return false;
        }
        i += 1;
    }
    proof { assert(text.rest().take(with.len() as int) =~= with@); }
    true
}

/// Reads decimal digits, all of them also when the number is too large.
fn digits(text: &mut Text<u8>) -> (r: Option<u64>)
    ensures
        ({
            let t = old(text).rest();
            &&& 0 <= run(t) <= t.len()
            &&& final(text).rest() == t.skip(run(t))
            &&& r matches Some(v) ==> v == worth(t.take(run(t)))
            &&& r is None ==> worth(t.take(run(t))) > u64::MAX
        }),
{
    let ghost t = text.rest();
    let mut n = Some(0u64);
    let ghost mut i = 0int;
    proof {
        assert(t.skip(0) =~= t);
        assert(t.take(0) =~= Seq::<u8>::empty());
    }
    loop
        invariant_except_break
            run(t) == i + run(t.skip(i)),
        invariant
            0 <= i <= t.len(), text.rest() == t.skip(i),
            n matches Some(v) ==> v == worth(t.take(i)),
            n is None ==> worth(t.take(i)) > u64::MAX,
        ensures i == run(t),
        decreases t.len() - i,
    {
        let c = text.char_at(0);
        let d = c.wrapping_sub(b'0') as u64;
        if d > 9 {
            proof { assert(run(t.skip(i)) == 0); }
            break;
        }
        n = match n {
            Some(v) if v < u64::MAX / 10 || v == u64::MAX / 10 && d <= u64::MAX % 10 => Some(v * 10 + d),
            _ => None,
        };
        text.skip();
        proof {
            assert(t.skip(i).skip(1) =~= t.skip(i + 1));
            assert(t.take(i + 1).drop_last() =~= t.take(i));
            assert(t.take(i + 1).last() == c);
            i = i + 1;
        }
    }
    if n.is_none() {
        out_of_range();
    }
    n
}

/// Reads the salt.
fn salt<'a>(text: Text<'a, u8>, Ghost(rounds): Ghost<int>, Ghost(explicit): Ghost<bool>) -> (r: Option<&'a [u8]>)
    ensures
        r.is_none() <==> salted(rounds, explicit, text.rest()).is_none(),
        r matches Some(s) ==> s.len() <= 16 && salted(rounds, explicit, text.rest()) == Some((rounds, explicit, s@)),
{
    let ghost s = text.rest();
    let mut n = 0;
    proof { assert(s.skip(0) =~= s); }
    while n < SALT_MAX
        invariant_except_break
            n <= 16, n <= s.len(), s == text.rest(),
            upto(s, 16) == n + upto(s.skip(n as int), 16 - n),
            forall|i: int| 0 <= i < n ==> !harmful(#[trigger] s[i]),
        ensures
            n <= 16, n <= s.len(), n == upto(s, 16),
            forall|i: int| 0 <= i < n ==> !harmful(#[trigger] s[i]),
        decreases 16 - n,
    {
        let c = text.char_at(n);
        if c == 0 || c == b'$' {
            break;
        }
        proof {
            assert(s.skip(n as int).skip(1) =~= s.skip(n + 1));
            within(s.skip(n + 1), 15 - n);
        }
        if c == b'\n' || c == b':' {
            proof {
                let all = s.take(upto(s, 16));
                assert(harmful(all[n as int]));
            }
            return None;
        }
        n += 1;
    }
    Some(text.first(n))
}

/// The salt is a part of the text.
proof fn within(s: Seq<u8>, most: int)
    ensures 0 <= upto(s, most) <= s.len(), most >= 0 ==> upto(s, most) <= most,
    decreases s.len(),
{
    if most > 0 && s.len() > 0 { within(s.skip(1), most - 1); }
}

/// Reads a setting as musl does.
fn parse<'a>(text: Text<'a, u8>) -> (r: Option<Setting<'a>>)
    ensures
        r.is_none() <==> parsed(text.rest()).is_none(),
        r matches Some(s) ==> s.wf() && parsed(text.rest()) == Some(s.parts()),
{
    let ghost whole = text.rest();
    let mut text = text;
    let mark = [b'$', MARK, b'$'];
    proof { assert(mark@ =~= seq![36u8, MARK, 36u8]); }
    if !begins(&text, &mark) {
        return None;
    }
    text.pass(3);
    let mut rounds = ROUNDS;
    let explicit = begins(&text, &WORD);
    if explicit {
        text.pass(7);
        if text.char_at(0).wrapping_sub(b'0') > 9 {
            return None;
        }
        let said = digits(&mut text);
        if text.char_at(0) != b'$' {
            return None;
        }
        match said {
            Some(n) if n <= ROUNDS_MAX as u64 => rounds = if n < ROUNDS_MIN as u64 { ROUNDS_MIN } else { n as u32 },
            _ => return None,
        }
        let ghost t = whole.skip(3).skip(7);
        text.pass(1);
        proof { assert(t.skip(run(t)).skip(1) =~= t.skip(run(t) + 1)); }
    }
    let salt = salt(text, Ghost(rounds as int), Ghost(explicit))?;
    Some(Setting { rounds, explicit, salt })
}

/// Hashes `n` bytes of the digest, repeated.
fn repeat(h: &mut Sha, n: usize, digest: &[u8; SIZE]) {
    let mut n = n;
    while n > SIZE
        decreases n,
    {
        h.update(digest);
        n -= SIZE;
    }
    h.update(head(digest, n));
}

fn hash(key: &[u8], salt: &[u8], rounds: u32) -> [u8; SIZE]
    requires key.len() <= 256, salt.len() <= 16,
{
    let mut h = Sha::new();
    h.update(key);
    h.update(salt);
    h.update(key);
    let b = h.finish();
    let mut h = Sha::new();
    h.update(key);
    h.update(salt);
    repeat(&mut h, key.len(), &b);
    let mut bits = key.len();
    while bits != 0
        decreases bits,
    {
        h.update(if bits & 1 != 0 { &b } else { key });
        proof { assert(bits >> 1 < bits) by (bit_vector) requires bits != 0; }
        bits >>= 1;
    }
    let mut a = h.finish();
    let mut h = Sha::new();
    for _i in 0..key.len() {
        h.update(key);
    }
    let dp = h.finish();
    let mut h = Sha::new();
    for _i in 0..16 + a[0] as u32 {
        h.update(salt);
    }
    let ds = h.finish();
    let ds = head(&ds, salt.len());
    for i in 0..rounds {
        let mut h = Sha::new();
        if i % 2 != 0 {
            repeat(&mut h, key.len(), &dp);
        } else {
            h.update(&a);
        }
        if i % 3 != 0 {
            h.update(ds);
        }
        if i % 7 != 0 {
            repeat(&mut h, key.len(), &dp);
        }
        if i % 2 != 0 {
            h.update(&a);
        } else {
            repeat(&mut h, key.len(), &dp);
        }
        a = h.finish();
    }
    a
}

/// The result for a key and a setting.
fn formatted(key: &[u8], setting: &Setting) -> (r: Line<ROOM>)
    requires key.len() <= 256, setting.wf(),
    ensures r.wf(), result(r.text(), front(setting.parts()), count()),
{
    let md = hash(key, setting.salt, setting.rounds);
    let mut line = Line::new();
    line.push(b'$');
    line.push(MARK);
    line.push(b'$');
    if setting.explicit {
        line.append(&WORD);
        line.number(setting.rounds);
        line.push(b'$');
    }
    line.append(setting.salt);
    line.push(b'$');
    let ghost front = front(setting.parts());
    proof {
        assert(line.text() =~= front);
        assert(front.take(front.len() as int) =~= front);
    }
    line.groups(&md, &PLACES, Ghost(front));
    line.digits(last(&md), LAST, Ghost(front));
    line.close(Ghost(front));
    line
}

/// The result for a key and a setting, or none if musl refuses one of them.
fn crypt(key: &[u8], setting: Text<u8>) -> (r: Option<Line<ROOM>>)
    ensures
        r.is_none() <==> key.len() > 256 || parsed(setting.rest()).is_none(),
        r matches Some(line) ==> line.wf() && result(line.text(), front(parsed(setting.rest()).unwrap()), count()),
{
    if key.len() > KEY_MAX {
        return None;
    }
    let setting = parse(setting)?;
    Some(formatted(key, &setting))
}

/// The self-test of musl: a known answer. It also overwrites the stack of the first call.
fn healthy() -> bool {
    let setting = Setting { rounds: 1234, explicit: true, salt: &TEST_SALT };
    let check = formatted(&TEST_KEY, &setting);
    let mut wrong = 0;
    for i in 0..TEST_HASH.len() {
        wrong |= check.bytes[i] ^ TEST_HASH[i];
    }
    wrong == 0
}

/// # Safety
/// The key and the setting are strings, and the result has room for `ROOM` bytes. It may be
/// the memory of the setting, which is not read any more when the result is written. A refused
/// setting or key leaves it as it was.
#[inline(always)]
pub(crate) unsafe fn answer(key: *const u8, setting: *const u8, output: *mut u8) -> *mut u8
    requires
        0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX, output@.addr != 0, output@.addr + ROOM <= usize::MAX,
{
    proof { crate::caller::layouts(); }
    // SAFETY: the contract; no byte of the key behind the 257th is read.
    let line = unsafe { crypt(limited(key, KEY_MAX + 1), Text::bytes(setting)) };
    let good = line.is_some();
    if let Some(line) = line {
        // SAFETY: the contract.
        let mut room = unsafe { Room::new(output, line.used) };
        room.copy(head(&line.bytes, line.used));
    }
    if healthy() && good { output } else { failed(false) }
}

}
