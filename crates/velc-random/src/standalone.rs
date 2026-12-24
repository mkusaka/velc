#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
// Deterministic legacy random state format, matching pinned musl v1.2.6.
// This is not a cryptographic random source.
use core::{
    ffi::c_char,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
};
use vstd::prelude::*;
const A: u64 = 6364136223846793005;
static LOCK: AtomicBool = AtomicBool::new(false);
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
#[derive(Copy, Clone)]
struct State {
    base: *mut u8,
    n: u32,
    i: u32,
    j: u32,
}
static mut LIVE: State = State {
    base: (&raw mut DEFAULT).cast(),
    n: 31,
    i: 3,
    j: 0,
};
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
verus! {
spec fn valid_ringsize(n:u32)->bool { n==7 || n==15 || n==31 || n==63 }
spec fn phase(i:int,j:int,n:int)->int { if i>=j {i-j} else {i+n-j} }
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
}
fn lock() {
    while LOCK
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        core::hint::spin_loop();
    }
}
fn unlock() {
    LOCK.store(false, Ordering::Release);
}
fn publish(s: State) {
    unsafe { (&raw mut LIVE).write(s) }
}
fn current() -> State {
    unsafe { (&raw const LIVE).read() }
}
fn save(s: State) {
    unsafe {
        s.base
            .cast::<u32>()
            .write_unaligned(saved_header(s.n, s.i, s.j));
    }
}
fn word(s: State, i: u32) -> *mut u32 {
    unsafe { s.base.add(payload_at(i)).cast() }
}
fn seed(s: &mut State, v: u32) {
    if s.n == 0 {
        unsafe { word(*s, 0).write_unaligned(v) };
        return;
    }
    s.i = seed_origin(s.n);
    s.j = 0;
    let image = seed_image(v, s.n);
    for (i, &value) in image.iter().take(s.n as usize).enumerate() {
        unsafe { word(*s, i as u32).write_unaligned(value) };
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn srandom(v: u32) {
    lock();
    let mut s = current();
    seed(&mut s, v);
    publish(s);
    unlock();
}
#[unsafe(no_mangle)]
/// # Safety
/// The retained buffer has the indicated size and remains live and writable until deselected.
pub unsafe extern "C" fn initstate(v: u32, p: *mut c_char, bytes: usize) -> *mut c_char {
    let Some(n) = degree(bytes) else {
        return ptr::null_mut();
    };
    if p.is_null() {
        invalid();
        return ptr::null_mut();
    }
    lock();
    let old = current();
    save(old);
    let mut new = State {
        base: p.cast(),
        n,
        i: old.i,
        j: old.j,
    };
    seed(&mut new, v);
    save(new);
    publish(new);
    unlock();
    old.base.cast()
}
fn invalid() {
    unsafe {
        __errno_location().write(22);
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Buffer contains a saved state of the indicated encoded class and remains live while selected.
pub unsafe extern "C" fn setstate(p: *mut c_char) -> *mut c_char {
    if p.is_null() {
        invalid();
        return ptr::null_mut();
    }
    lock();
    let old = current();
    if p.cast::<u8>() == old.base {
        save(old);
        unlock();
        return p;
    }
    let h = unsafe { p.cast::<u32>().read_unaligned() };
    let Some((n, i, j)) = unpack(h) else {
        unlock();
        invalid();
        return ptr::null_mut();
    };
    save(old);
    publish(State {
        base: p.cast(),
        n,
        i,
        j,
    });
    unlock();
    old.base.cast()
}
#[unsafe(no_mangle)]
pub extern "C" fn random() -> i64 {
    lock();
    let mut s = current();
    let k = if s.n == 0 {
        let p = word(s, 0);
        let n = lcg31(unsafe { p.read_unaligned() });
        unsafe { p.write_unaligned(n) };
        n
    } else {
        let a = word(s, s.i);
        let b = word(s, s.j);
        let (z, k, i, j) = ring_update(
            unsafe { a.read_unaligned() },
            unsafe { b.read_unaligned() },
            s.i,
            s.j,
            s.n,
        );
        unsafe { a.write_unaligned(z) };
        s.i = i;
        s.j = j;
        publish(s);
        k
    };
    unlock();
    k as i64
}

// Keep this private state consistent across normal fork, not the async-signal-safe _Fork path.
#[unsafe(no_mangle)]
pub extern "C" fn __velc_random_fork_gate(before: bool) {
    if before { lock() } else { unlock() }
}
core::arch::global_asm!(".hidden __velc_random_fork_gate");
