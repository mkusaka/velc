//! Linux x86_64 compatibility tables accessed by old binaries, not C macros.
use vstd::prelude::*;
verus! {
spec fn mask_model(c:int)->int {
    let up=65<=c<=90;
    let lo=97<=c<=122;
    let digit=48<=c<=57;
    let graph=33<=c<=126;
    (if up {256int}else{0int})+(if lo{512int}else{0int})+(if up||lo{1024int}else{0int})
        +(if digit{2048int}else{0int})
        +(if digit||65<=c<=70||97<=c<=102{4096int}else{0int})
        +(if c==32||9<=c<=13{8192int}else{0int})
        +(if 32<=c<=126{16384int}else{0int})
        +(if graph{32768int}else{0int})
        +(if c==9||c==32{1int}else{0int})
        +(if 0<=c<=31||c==127{2int}else{0int})
        +(if graph&&!up&&!lo&&!digit{4int}else{0int})
        +(if up||lo||digit{8int}else{0int})
}
#[allow(clippy::manual_range_contains)] // Const ranges and matching Verus syntax.
const fn mask(c:i32)->(r:u16)
    ensures r==mask_model(c as int),
{
    let up=65<=c&&c<=90;
    let lo=97<=c&&c<=122;
    let digit=48<=c&&c<=57;
    let graph=33<=c&&c<=126;
    (if up{256}else{0})+(if lo{512}else{0})+(if up||lo{1024}else{0})
        +(if digit{2048}else{0})
        +(if digit||65<=c&&c<=70||97<=c&&c<=102{4096}else{0})
        +(if c==32||9<=c&&c<=13{8192}else{0})
        +(if 32<=c&&c<=126{16384}else{0})
        +(if graph{32768}else{0})
        +(if c==9||c==32{1}else{0})
        +(if 0<=c&&c<=31||c==127{2}else{0})
        +(if graph&&!up&&!lo&&!digit{4}else{0})
        +(if up||lo||digit{8}else{0})
}
spec fn mapping(c:int,upper:bool)->int {
    if c<0||c>127{0}else if upper&&97<=c<=122{c-32}else if !upper&&65<=c<=90{c+32}else{c}
}
#[allow(clippy::manual_range_contains)]
const fn case_slot(c:i32,upper:bool)->(r:i32)
    ensures r==mapping(c as int,upper),
{
    if c<0||c>127{0}else if upper&&97<=c&&c<=122{c-32}else if !upper&&65<=c&&c<=90{c+32}else{c}
}
spec fn slot_index(b:int,c:int)->int {b+c}
const fn bias()->(r:usize)
  ensures r==128, forall|c:int| -128<=c<=255 ==> 0<=#[trigger] slot_index(r as int,c)<384,
{128}
const fn masks()->(r:[u16;384])
    ensures forall|i:int| 0<=i<384 ==> #[trigger] r[i]==mask_model(i-128),
{
    let mut table=[0u16;384];
    let mut i=0;
    while i<384
        invariant i<=384, forall|j:int|0<=j<i ==> #[trigger] table[j]==mask_model(j-128)
        decreases 384-i
    {
        table[i]=mask(i as i32-128);
        i+=1;
    }
    table
}
const fn cases(upper:bool)->(r:[i32;384])
    ensures forall|i:int| 0<=i<384 ==> #[trigger] r[i]==mapping(i-128,upper),
{
    let mut table=[0i32;384];
    let mut i=0;
    while i<384
        invariant i<=384, forall|j:int|0<=j<i ==> #[trigger] table[j]==mapping(j-128,upper)
        decreases 384-i
    {
        table[i]=case_slot(i as i32-128,upper);
        i+=1;
    }
    table
}
}

static MASK: [u16; 384] = masks();
static LOWER: [i32; 384] = cases(false);
static UPPER: [i32; 384] = cases(true);
// Static pointers are immutable and address distinct eternal table storage.
// The C return type in the provider strips the const qualifier from these
// pointer cells, but modifying them is not defined.
#[repr(transparent)]
struct Slot<T>(*const T);
unsafe impl<T: Sync> Sync for Slot<T> {}
static M: Slot<u16> = Slot(MASK.as_ptr().wrapping_add(bias()));
static L: Slot<i32> = Slot(LOWER.as_ptr().wrapping_add(bias()));
static U: Slot<i32> = Slot(UPPER.as_ptr().wrapping_add(bias()));

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __ctype_b_loc() -> *const *const u16 {
    &raw const M.0
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __ctype_tolower_loc() -> *const *const i32 {
    &raw const L.0
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __ctype_toupper_loc() -> *const *const i32 {
    &raw const U.0
}
