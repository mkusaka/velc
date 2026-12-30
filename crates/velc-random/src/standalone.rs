#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::unnecessary_cast)] // `c_char` has a sign on x86-64 only.
// Deterministic legacy random state format, matching pinned musl v1.2.6.
// This is not a cryptographic random source.
use caller::{at, at_mut, filled};
#[cfg(verus_keep_ghost)]
use caller::{layouts, lendable, pointing};
use core::{ffi::c_char, ptr};
use errno::set_errno;
use velc_base::caller;
use velc_base::errno;
use velc_lock::alone::Raw;
use velc_lock::locked::{Held, Locked, Rule};
use vstd::prelude::*;
const A: u64 = 6364136223846793005;
const fn default_words() -> [u32; 32] {
    let mut storage = [0u32; 32];
    let (mut s, mut i) = (1u64, 1);
    while i < 32 {
        s = s.wrapping_mul(A).wrapping_add(1);
        storage[i] = (s >> 32) as u32;
        i += 1;
    }
    storage[1] |= 1;
    storage
}
static mut DEFAULT: [u32; 32] = default_words();
verus! {
spec fn valid_ringsize(n:u32)->bool { n==7 || n==15 || n==31 || n==63 }
spec fn phase(i:int,j:int,n:int)->int { if i>=j {i-j} else {i+n-j} }
// Closed, so that a wrong image is refused and not searched without end.
#[verifier::opaque]
spec fn lcg64_spec(s:int)->int { (6364136223846793005int*s+1)%0x10000000000000000int }
spec fn seed_walk(v:int,k:nat)->int
    decreases k
{ if k==0 {v} else {lcg64_spec(seed_walk(v,(k-1) as nat))} }
spec fn seeded_word(v:int,k:nat)->int {
    let word=seed_walk(v,k+1)/0x100000000int;
    if k==0 {word+(1-word%2)} else {word}
}

fn degree(bytes:usize)->(n:Option<u32>)
 ensures n==if bytes<8 {None}else if bytes<32 {Some(0u32)}
  else if bytes<64{Some(7u32)}else if bytes<128{Some(15u32)}else if bytes<256{Some(31u32)}else{Some(63u32)},
 n.is_some() ==> ((n.unwrap() as int+1)*4<=bytes as int && bytes>=8)
{
 if bytes<8 {None}else if bytes<32 {Some(0)}else if bytes<64 {Some(7)}
 else if bytes<128 {Some(15)}else if bytes<256{Some(31)}else{Some(63)}
}
fn pack(n:u32,i:u32,j:u32)->(r:u32)
 requires n<=63,i<=255,j<=255
 ensures r>>16==n, (r>>8)&255==i, r&255==j
{
 let r=(n<<16)|(i<<8)|j;
 assert(r>>16==n && (r>>8)&255==i && r&255==j) by(bit_vector)
 requires n<=63,i<=255,j<=255,r==(n<<16)|(i<<8)|j;
 r
}
fn unpack(h:u32)->(r:Option<(u32,u32,u32)>)
 ensures r.is_some()==((h>>16)==0 || (((h>>16)==7 || (h>>16)==15 || (h>>16)==31 || (h>>16)==63)
   && ((h>>8)&255)<(h>>16) && (h&255)<(h>>16))),
 r.is_some() ==> r.unwrap()==(h>>16,(h>>8)&255,h&255)
{
 let n=h>>16;
 let i=(h>>8)&255;
 let j=h&255;
 if n==0 || (matches!(n,7|15|31|63) && i<n && j<n) {Some((n,i,j))}else{None}
}
fn seed_origin(n:u32)->(i:u32)
 requires n==7 || n==15 || n==31 || n==63
 ensures i<n,i==if n==31 || n==7 {3u32}else{1u32}
{if n==31 || n==7 {3}else{1}}
fn advance64(s:u64)->(r:u64)
 ensures r as int==lcg64_spec(s as int)
{
 proof { reveal(lcg64_spec); }
 let x=s.wrapping_mul(6364136223846793005);
 proof {vstd::arithmetic::div_mod::lemma_add_mod_noop(6364136223846793005int*s as int,1,0x10000000000000000int);}
 x.wrapping_add(1)
}
fn upper_word(s:u64)->(r:u32)
 ensures r as int==s as int/0x100000000int
{
 let hi=s>>32;
 assert(hi<=0xffffffff && hi==s/0x100000000) by(bit_vector) requires hi==s>>32;
 hi as u32
}
fn first_odd(w:u32)->(r:u32)
    ensures r as int==w as int + (1-w as int%2)
{
    let r=w|1;
    assert(r==w+(1-w%2)) by(bit_vector) requires r==w|1;
    r
}
fn seed_image(v:u32,n:u32)->(out:[u32;63])
    requires valid_ringsize(n)
    ensures forall|k:int| 0<=k<n ==> #[trigger] out[k]==seeded_word(v as int,k as nat)
{
    let mut out=[0u32;63];
    let mut i=0usize;
    let mut s=v as u64;
    while i<n as usize && i<63
        invariant i<=n<=63,
            s as int==seed_walk(v as int,i as nat),
            forall|k:int| 0<=k<i ==> #[trigger] out[k]==seeded_word(v as int,k as nat)
        decreases n as int-i as int
    {
        let l=advance64(s);
        assert(seed_walk(v as int,(i+1) as nat)==lcg64_spec(seed_walk(v as int,i as nat)));
        let w=upper_word(l);
        let next=if i==0 {first_odd(w)} else {w};
        assert(next==seeded_word(v as int,i as nat)) by { reveal(seeded_word); }
        out[i]=next;
        assert(out[i as int]==next);
        i+=1;
        s=l;
    }
    out
}
fn saved_header(n:u32,i:u32,j:u32)->(r:u32)
    requires (n==0 && i<=255 && j<=255) || (valid_ringsize(n) && i<n && j<n)
    ensures r>>16==n, (r>>8)&255==i, r&255==j,
      (r>>16)==0 || (valid_ringsize(r>>16) && ((r>>8)&255)<(r>>16) && (r&255)<(r>>16))
{
    pack(n,i,j)
}
fn lcg31(s:u32)->(r:u32)
 ensures r<=0x7fffffff,
 r as int==((1103515245int*s as int+12345)%0x100000000int)%0x80000000int
{
 let x=s.wrapping_mul(1103515245);
 proof {vstd::arithmetic::div_mod::lemma_add_mod_noop(1103515245int*s as int,12345,0x100000000int);}
 let y=x.wrapping_add(12345);
 assert(y&0x7fffffff==y%0x80000000) by(bit_vector);
 y&0x7fffffff
}
fn ring_update(a:u32,b:u32,i:u32,j:u32,n:u32)->(r:(u32,u32,u32,u32))
 requires i<n<=63,j<n
 ensures r.0 as int==(a as int+b as int)%0x100000000,
 r.1 as int==r.0 as int/2,r.1<=0x7fffffff,
 r.2<n,r.3<n, phase(r.2 as int,r.3 as int,n as int)==phase(i as int,j as int,n as int),
 r.2==if i+1==n {0u32}else{i.wrapping_add(1)},
 r.3==if j+1==n {0u32}else{j.wrapping_add(1)}
{
 let z=a.wrapping_add(b);
 let k=z>>1;
 assert(k==z/2 && k<=0x7fffffff) by(bit_vector) requires k==z>>1;
 (z,k,if i+1==n {0}else{i+1},if j+1==n {0}else{j+1})
}
fn payload_at(i:u32)->(r:usize)
 requires i<63
 ensures r as int==4*(i as int+1),4<=r<=252
{(4*(i+1)) as usize}

/// The generator that is selected. Its ring begins with a word for `saved_header`.
struct State {
    base: Raw<u8>,
    n: u32,
    i: u32,
    j: u32,
}
/// The words of a ring. The smallest one has no indices and is a single number.
spec fn words(n: u32) -> int { if n == 0 { 2 } else { n + 1 } }
impl State {
    /// There is a ring, which does not wrap around. `seed` gives it new indices.
    spec fn based(self) -> bool {
        &&& self.base.0@.addr != 0 && self.base.0@.addr + 4 * words(self.n) <= usize::MAX
        &&& (self.n == 0 || valid_ringsize(self.n)) && self.i <= 255 && self.j <= 255
    }
}
impl Rule for State {
    /// The indices are in the ring.
    #[inline(always)]
    closed spec fn good(self) -> bool {
        self.based() && (self.n == 0 || self.i < self.n && self.j < self.n)
    }
}
/// What is trusted is that a static object is not at zero and does not wrap around.
#[verifier::external_body]
const fn first() -> (r: State)
    ensures r.good(),
{
    State { base: Raw((&raw mut DEFAULT).cast()), n: 31, i: 3, j: 0 }
}
exec static LIVE: Locked<State>
    ensures true,
{
    Locked::new(first())
}

/// # Safety
/// Start with no outstanding loan on this thread. Exclude reentry and first
/// peers until the state is good again and call `leave` on every exit.
#[inline(always)]
unsafe fn enter() -> (r: Held<'static, State>)
    ensures r.state().good(),
{
    // SAFETY: the caller supplies M10. B13 covers compiler copies. These
    // entries are not signal-safe; normal fork still closes the gate.
    unsafe { LIVE.enter_leaf() }
}

#[inline(always)]
fn load(ring: &[u8], k: usize) -> u32
    requires k + 4 <= ring.len(),
{
    let (a, b, c, d) = (*at(ring, k), *at(ring, k + 1), *at(ring, k + 2), *at(ring, k + 3));
    a as u32 | (b as u32) << 8 | (c as u32) << 16 | (d as u32) << 24
}
#[inline(always)]
fn store(ring: &mut [u8], k: usize, v: u32)
    requires k + 4 <= old(ring).len(),
    ensures final(ring).len() == old(ring).len(),
{
    *at_mut(ring, k) = v as u8;
    *at_mut(ring, k + 1) = (v >> 8) as u8;
    *at_mut(ring, k + 2) = (v >> 16) as u8;
    *at_mut(ring, k + 3) = (v >> 24) as u8;
}
/// The ring of the generator that is selected.
#[inline(always)]
fn ring(s: &State) -> (r: &'static mut [u8])
    requires s.based(),
    ensures r.len() == 4 * words(s.n),
{
    proof { layouts(); }
    let n = if s.n == 0 { 1 } else { s.n };
    // SAFETY: who selected it keeps it alive and leaves it alone until another one is
    // selected, and we have exclusive access (M10).
    unsafe { filled(s.base.0, payload_at(n - 1) + 4) }
}
fn save(s: &State)
    requires s.good(),
{
    store(ring(s), 0, saved_header(s.n, s.i, s.j));
}
fn seed(s: &mut State, v: u32)
    requires old(s).based(),
    ensures final(s).good(), final(s).base == old(s).base, final(s).n == old(s).n,
{
    let n = s.n;
    if n == 0 {
        store(ring(s), payload_at(0), v);
        return;
    }
    s.i = seed_origin(n);
    s.j = 0;
    let image = seed_image(v, n);
    let words = ring(s);
    let mut i = 0u32;
    while i < n
        invariant i <= n <= 63, words.len() == 4 * (n + 1),
        decreases n - i,
    {
        store(words, payload_at(i), *at(&image, i as usize));
        i += 1;
    }
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn srandom(v: u32) {
    // SAFETY: sole loan, no callbacks; seed restores good before leave.
    let mut live = unsafe { enter() };
    seed(live.state_mut(), v);
    live.leave();
}
/// # Safety
/// The retained buffer has the indicated size and remains live and writable until deselected.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn initstate(v: u32, p: *mut c_char, bytes: usize) -> *mut c_char
    requires p@.addr == 0 || p@.addr + bytes <= usize::MAX,
{
    let Some(n) = degree(bytes) else {
        return ptr::null_mut();
    };
    if p.addr() == 0 {
        set_errno(22);
        return ptr::null_mut();
    }
    // SAFETY: sole loan, no callbacks or exits before seed, save and leave.
    let mut live = unsafe { enter() };
    let s = live.state_mut();
    let old = s.base.0;
    save(s);
    let (i, j) = (s.i, s.j);
    *s = State { base: Raw(p as *mut u8), n, i, j };
    seed(s, v);
    save(s);
    live.leave();
    old as *mut c_char
}
/// # Safety
/// Buffer contains a saved state of the indicated encoded class and remains live while selected.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn setstate(p: *mut c_char) -> *mut c_char
    // The memory of a process ends long before the last address.
    requires p@.addr == 0 || p@.addr + 256 <= usize::MAX,
{
    if p.addr() == 0 {
        set_errno(22);
        return ptr::null_mut();
    }
    // SAFETY: sole loan, no callbacks; every path leaves the original or
    // validated state before returning or setting errno.
    let mut live = unsafe { enter() };
    let s = live.state_mut();
    let old = s.base.0;
    if p.addr() == old.addr() {
        save(s);
        live.leave();
        return p;
    }
    proof { layouts(); }
    // SAFETY: every state begins with this word.
    let h = load(unsafe { filled(p as *mut u8, 4) }, 0);
    let Some((n, i, j)) = unpack(h) else {
        live.leave();
        set_errno(22);
        return ptr::null_mut();
    };
    assert((h >> 8) & 255 <= 255 && h & 255 <= 255) by (bit_vector);
    save(s);
    *s = State { base: Raw(p as *mut u8), n, i, j };
    live.leave();
    old as *mut c_char
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn random() -> i64 {
    // SAFETY: sole loan, no callbacks; both updates preserve good and leave.
    let mut live = unsafe { enter() };
    let s = live.state_mut();
    let words = ring(s);
    let k = if s.n == 0 {
        let a = payload_at(0);
        let k = lcg31(load(words, a));
        store(words, a, k);
        k
    } else {
        let a = payload_at(s.i);
        let b = payload_at(s.j);
        let (z, k, i, j) = ring_update(load(words, a), load(words, b), s.i, s.j, s.n);
        store(words, a, z);
        s.i = i;
        s.j = j;
        k
    };
    live.leave();
    k as i64
}
}

// Keep this private state consistent across normal fork, not the async-signal-safe _Fork path.
#[unsafe(no_mangle)]
pub extern "C" fn __velc_random_fork_gate(before: bool) {
    if before {
        LIVE.close();
    } else {
        // SAFETY: fork calls this in pairs.
        unsafe { LIVE.reopen() };
    }
}
core::arch::global_asm!(".hidden __velc_random_fork_gate");
