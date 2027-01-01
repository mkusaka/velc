#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    mem::{align_of, offset_of, size_of},
    sync::atomic::{AtomicI32, AtomicU64, Ordering},
};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::{auxv, caller, caller::look as header_byte};
use vstd::prelude::*;

verus! {
#[repr(C)]
pub struct ThreadAttr {
    pub stack: usize,
    pub guard_size: usize,
    pub end: usize,
    pub detach: i32,
    pub inherit: i32,
    pub policy: i32,
    pub priority: i32,
    pub reserved: [i32; 4],
}
}
const _: () = assert!(
    offset_of!(ThreadAttr, stack) == 0
        && offset_of!(ThreadAttr, guard_size) == 8
        && offset_of!(ThreadAttr, inherit) == 28
        && offset_of!(ThreadAttr, policy) == 32
        && size_of::<ThreadAttr>() == 56
        && align_of::<ThreadAttr>() == 8
        && offset_of!(ThreadAttr, end) == 16
        && offset_of!(ThreadAttr, detach) == 24
        && offset_of!(ThreadAttr, priority) == 36
        && offset_of!(ThreadAttr, reserved) == 40
);

verus! {
fn init_thread(stack:usize,guard_size:usize)->(a:ThreadAttr)
 ensures a.stack==stack, a.guard_size==guard_size, a.end==0, a.detach==0,
 a.inherit==0, a.policy==0, a.priority==0, a.reserved@ == seq![0i32,0,0,0]
{ThreadAttr{stack,guard_size,end:0,detach:0,inherit:0,policy:0,priority:0,reserved:[0;4]}}

fn normal_default(a:&ThreadAttr)->(ok:bool)
 ensures ok==(a.end==0 && a.detach==0 && a.inherit==0 && a.policy==0 &&
      a.priority==0 && a.reserved[0]==0 && a.reserved[1]==0 && a.reserved[2]==0 && a.reserved[3]==0)
{a.end==0 && a.detach==0 && a.inherit==0 && a.policy==0 && a.priority==0 &&
    a.reserved[0]==0 && a.reserved[1]==0 && a.reserved[2]==0 && a.reserved[3]==0}

fn default_parts(word:u64)->(p:(usize,usize))
 ensures p.0 as int==word as int%16777216,p.1 as int==word as int/16777216
{((word%16777216) as usize,(word/16777216) as usize)}

fn default_word(stack:usize,guard:usize)->(w:u64)
 requires 131072<=stack<=8388608,8192<=guard<=1048576
 ensures w<17592202821632,w as int%16777216==stack as int,w as int/16777216==guard as int
{
 let w=guard as u64*16777216+stack as u64;
 proof { vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(w as int,16777216,guard as int,stack as int); }
 w
}

fn merge_defaults(s:usize,g:usize,ns:usize,ng:usize)->(p:(usize,usize))
 requires 131072<=s<=8388608,8192<=g<=1048576
 ensures p.0==if ns<=s{s}else if ns<8388608{ns}else{8388608},
         p.1==if ng<=g{g}else if ng<1048576{ng}else{1048576},
         s<=p.0<=8388608,g<=p.1<=1048576
{(s.max(ns.min(8388608)),g.max(ng.min(1048576)))}

#[inline]
pub fn init_word()->(r:(u32,i32))
 ensures r==(0u32,0i32),
     word_observed(WordAttr::Kind,r.0)==0,
     word_observed(WordAttr::Robust,r.0)==0,
     word_observed(WordAttr::Protocol,r.0)==0,
     word_observed(WordAttr::Shared,r.0)==0,
     word_observed(WordAttr::Clock,r.0)==0,
     word_observed(WordAttr::CondShared,r.0)==0,
     word_observed(WordAttr::BarrierShared,r.0)==0,
{
    proof {
        assert((0u32&3)==0 && (0u32&0x7fffffff)==0 &&
               ((0u32>>2)&1)==0 && ((0u32>>3)&1)==0 &&
               ((0u32>>7)&1)==0 && (0u32>>31)==0) by(bit_vector);
    }
    (0,0)
}

#[inline]
pub fn get_scope()->(r:(i32,i32))
 ensures r==(0i32,0i32)
{(0,0)}

#[inline]
pub fn get_stack(a:&ThreadAttr)->(r:(i32,usize,usize))
 ensures
   a.end==0 ==> r==(22i32,0usize,0usize),
   a.end!=0 ==> r.0==0 && r.2==a.stack
     && r.1 as int==if a.end>=a.stack {a.end as int-a.stack as int}
         else {a.end as int-a.stack as int+usize::MAX as int+1}
{
 if a.end==0 {(22,0,0)}else{(0,modular_sub(a.end,a.stack),a.stack)}
}

#[inline]
pub fn read_guard(a:&ThreadAttr)->(r:(usize,i32))
 ensures r.0==a.guard_size, r.1==0
{(a.guard_size,0)}

#[inline]
pub fn read_stack(a:&ThreadAttr)->(r:(usize,i32))
 ensures r.0==a.stack, r.1==0
{(a.stack,0)}

#[inline]
pub fn decode_mutex_type(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Kind,w), r.0>=0, r.0 as u32 == w%4, r.1==0
{
 assert((w&3) == w%4) by(bit_vector);
 ((w&3) as i32,0)
}

#[inline]
pub fn decode_mutex_robust(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Robust,w), r.0>=0, r.0 as u32 == (w/4)%2, r.1==0
{
 assert(((w>>2)&1) == (w/4)%2) by(bit_vector);
 (((w>>2)&1) as i32,0)
}

#[inline]
pub fn decode_mutex_protocol(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Protocol,w), r.0>=0, r.0 as u32 == (w/8)%2, r.1==0
{
 assert(((w>>3)&1) == (w/8)%2) by(bit_vector);
 (((w>>3)&1) as i32,0)
}

#[inline]
pub fn decode_mutex_shared(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Shared,w), r.0>=0, r.0 as u32 == (w/128)%2, r.1==0
{
 assert(((w>>7)&1) == (w/128)%2) by(bit_vector);
 (((w>>7)&1) as i32,0)
}

#[inline]
pub fn decode_cond_clock(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Clock,w), r.0>=0, r.0 as u32 == w%0x80000000, r.1==0
{
 assert((w&0x7fffffff) == w%0x80000000) by(bit_vector);
 ((w&0x7fffffff) as i32,0)
}

#[inline]
pub fn decode_cond_shared(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::CondShared,w), r.0>=0, r.0 as u32 == w/0x80000000, r.1==0
{
 assert((w>>31) == w/0x80000000) by(bit_vector);
 ((w>>31) as i32,0)
}

#[inline]
pub fn decode_barrier_shared(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::BarrierShared,w), r.0==if w==0 {0i32}else{1i32}, r.1==0
{(if w==0 {0}else{1},0)}
fn stack_ok(n:usize)->(r:bool)
 ensures r==(2048<=n && n as int <= 2048 + (usize::MAX/4) as int)
{n>=2048 && n-2048<=usize::MAX/4}

fn guard_ok(n:usize)->(r:bool)
 ensures r==(n as int <= (usize::MAX/8) as int)
{n<=usize::MAX/8}

fn field_ok(n:i32,max:i32)->(r:bool)
 ensures r==(0<=n<=max)
{n>=0 && n<=max}

fn clock_ok(n:i32)->(r:bool)
 ensures r==(n>=0 && n!=2 && n!=3)
{n>=0 && n!=2 && n!=3}

#[inline]
pub fn scope_result(n:i32)->(r:i32)
 ensures r==if n==0 {0i32}else if n==1{95i32}else{22i32}
{match n {0=>0,1=>95,_=>22}}

fn pack(old:u32,mask:u32,new:u32)->(r:u32)
 ensures
 r == (old & !mask) | (new & mask),
 r & !mask == old & !mask,
 r & mask == new & mask
{
 let r=(old & !mask)|(new & mask);
 assert(((old & !mask)|(new & mask)) & !mask == old & !mask) by(bit_vector);
 assert(((old & !mask)|(new & mask)) & mask == new & mask) by(bit_vector);
 r
}
fn table_bytes(count:usize)->(n:usize)
 requires count <= 65535
 ensures n as int == 56 * count as int
{count*56}

fn table_offset(i:usize,_count:usize)->(n:usize)
 requires i<_count <= 65535
 ensures n as int==56*i as int, n as int+48<=56*_count as int
{i*56}

fn default_stack(old:usize,kind:u32,sz:usize)->(n:usize)
 requires 131072<=old<=8388608
 ensures 131072<=n<=8388608,
 n==if kind==0x6474e551 && sz>old {if sz<8388608 {sz}else{8388608}}else{old}
{if kind==0x6474e551 && sz>old { sz.min(8388608) } else {old}}

fn modular_add(a:usize,b:usize)->(n:usize)
 ensures n as int==if a as int+b as int<=usize::MAX as int {a as int+b as int}
 else { (a as int+b as int)-usize::MAX as int-1 }
{if b<=usize::MAX-a {a+b}else{b-(usize::MAX-a)-1}}

fn modular_sub(a:usize,b:usize)->(n:usize)
 ensures n as int==if a>=b {a as int-b as int}
 else {a as int-b as int+usize::MAX as int+1}
{if a>=b {a-b}else{usize::MAX-(b-a)+1}}

fn kernel_error(r:usize)->(e:i32)
 ensures if r>=usize::MAX-4094 {1<=e<=4095 && r as int+e as int==usize::MAX as int+1} else {e==0}
{if r>=usize::MAX-4094 {(usize::MAX-r+1) as i32}else{0}}
#[inline(always)]
pub open spec fn stable_head(a:&ThreadAttr,b:&ThreadAttr)->bool {
    a.stack==b.stack && a.guard_size==b.guard_size && a.end==b.end && a.reserved@==b.reserved@
}
#[derive(Clone,Copy)]
pub enum IntAttr { Detach, Inherit, Policy, Priority }

#[inline(always)]
pub open spec fn int_observed(a:&ThreadAttr,k:IntAttr)->i32 {
    match k {IntAttr::Detach=>a.detach,IntAttr::Inherit=>a.inherit,
        IntAttr::Policy=>a.policy,IntAttr::Priority=>a.priority}
}
#[inline(always)]
pub fn read_int_attr(a:&ThreadAttr,k:IntAttr)->(r:(i32,i32))
    ensures r.0==int_observed(a,k),r.1==0
{
    (match k {IntAttr::Detach=>a.detach,IntAttr::Inherit=>a.inherit,
        IntAttr::Policy=>a.policy,IntAttr::Priority=>a.priority},0)
}

#[inline(always)]
pub fn set_int_attr(a:&mut ThreadAttr,field:IntAttr,n:i32)->(r:i32)
    ensures
        r==if matches!(field,IntAttr::Detach|IntAttr::Inherit) && !(0<=n<=1){22i32}else{0i32},
        stable_head(old(a),final(a)),
        int_observed(final(a),field)==if r==0 {n}else{int_observed(old(a),field)},
        final(a).detach==if r==0 && matches!(field,IntAttr::Detach){n}else{old(a).detach},
        final(a).inherit==if r==0 && matches!(field,IntAttr::Inherit){n}else{old(a).inherit},
        final(a).policy==if r==0 && matches!(field,IntAttr::Policy){n}else{old(a).policy},
        final(a).priority==if r==0 && matches!(field,IntAttr::Priority){n}else{old(a).priority}
{
    match field {
        IntAttr::Detach => {if !field_ok(n,1){return 22} a.detach=n;}
        IntAttr::Inherit=> {if !field_ok(n,1){return 22} a.inherit=n;}
        IntAttr::Policy=> a.policy=n,
        IntAttr::Priority=>a.priority=n,
    }
    0
}
#[inline(always)]
pub open spec fn stable_tail(a:&ThreadAttr,b:&ThreadAttr)->bool {
    a.detach==b.detach && a.inherit==b.inherit && a.policy==b.policy &&
    a.priority==b.priority && a.reserved@==b.reserved@
}
#[inline(always)]
pub fn set_guard(a:&mut ThreadAttr,n:usize)->(r:i32)
    ensures
      r==if n<=usize::MAX/8 {0i32}else{22i32},
      final(a).guard_size==if r==0 {n}else{old(a).guard_size},
      final(a).stack==old(a).stack && final(a).end==old(a).end && stable_tail(old(a),final(a))
{
    if !guard_ok(n) {return 22;}
    a.guard_size=n;
    0
}
#[inline(always)]
pub open spec fn wrap_add(a:usize,b:usize)->int {
    if a as int+b as int<=usize::MAX as int {a as int+b as int}else{a as int+b as int-usize::MAX as int-1}
}
#[inline(always)]
pub fn set_stack(a:&mut ThreadAttr,addr:Option<usize>,n:usize)->(r:i32)
    ensures
      r==if 2048<=n && n as int<=2048+(usize::MAX/4) as int{0i32}else{22i32},
      final(a).guard_size==old(a).guard_size && stable_tail(old(a),final(a)),
      final(a).stack==if r==0{n}else{old(a).stack},
      final(a).end as int==if r!=0 {old(a).end as int} else if addr.is_some(){wrap_add(addr.unwrap(),n)}else{0int},
      r==0 && addr.is_some() && final(a).end!=0 ==>
            (if final(a).end>=n {final(a).end as int-n as int}
             else{final(a).end as int-n as int+usize::MAX as int+1})==addr.unwrap() as int
{
    if !stack_ok(n) {return 22;}
    a.end=match addr{Some(base)=>modular_add(base,n),None=>0};
    a.stack=n;
    0
}

#[derive(Clone,Copy)]
pub enum WordAttr { Kind, Robust, Protocol, Shared, Clock, CondShared, BarrierShared }
#[inline(always)]
pub open spec fn word_layout(k:WordAttr)->(u32,u32) {
    match k {
        WordAttr::Kind=>(3,0),WordAttr::Robust=>(4,2),WordAttr::Protocol=>(8,3),
        WordAttr::Shared=>(128,7),WordAttr::Clock=>(0x7fffffff,0),
        WordAttr::CondShared=>(0x80000000,31),WordAttr::BarrierShared=>(0xffffffff,31),
    }
}
#[inline(always)]
pub open spec fn word_observed(k:WordAttr,word:u32)->u32 {
    match k {
        WordAttr::Kind=>word&3,
        WordAttr::Robust=>(word>>2)&1,
        WordAttr::Protocol=>(word>>3)&1,
        WordAttr::Shared=>(word>>7)&1,
        WordAttr::Clock=>word&0x7fffffff,
        WordAttr::CondShared=>word>>31,
        WordAttr::BarrierShared=>if word!=0 {1}else{0},
    }
}

#[inline(always)]
pub open spec fn admitted_word(k:WordAttr,n:i32)->bool {
    match k {
        WordAttr::Kind=>0<=n<=2,
        WordAttr::Clock=>n>=0 && n!=2 && n!=3,
        _=>0<=n<=1,
    }
}
#[inline(always)]
pub open spec fn updated_word(old:u32,k:WordAttr,n:i32)->u32 {
    let (mask, shift) = word_layout(k);
    let value = n as u32;
    let placed = if shift == 0 { value } else { value << shift };
    (old & !mask) | (placed & mask)
}

#[inline(always)]
fn encode_word(old:u32,k:WordAttr,n:i32)->(r:u32)
    requires admitted_word(k,n)
    ensures
        r == updated_word(old,k,n),
        (r & !word_layout(k).0)==(old & !word_layout(k).0),
        word_observed(k,r)==n as u32,
        matches!(k,WordAttr::BarrierShared) ==> r==(n as u32)<<31,
{
    let v=n as u32;
    match k {
        WordAttr::Kind=> {
            let r=pack(old,3,v);
            assert(r&3==v) by(bit_vector) requires r&3==v&3,v<=2;
            assert(word_layout(k)==(3u32,0u32));
            assert(word_observed(k,r)==v);
            assert(r & !3u32==old & !3u32);
            r
        },
        WordAttr::Robust=>{
            let r=pack(old,4,v<<2);
            assert(((r>>2)&1)==v) by(bit_vector) requires r&4==(v<<2)&4,v<=1;
            assert(word_layout(k)==(4u32,2u32));
            assert(word_observed(k,r)==v);
            assert(r & !4u32==old & !4u32);
            r
        },
        WordAttr::Protocol=>{
            let r=pack(old,8,v<<3);
            assert(((r>>3)&1)==v) by(bit_vector) requires r&8==(v<<3)&8,v<=1;
            assert(word_layout(k)==(8u32,3u32));
            assert(word_observed(k,r)==v);
            assert(r & !8u32==old & !8u32);
            r
        },
        WordAttr::Shared=>{
            let r=pack(old,128,v<<7);
            assert(((r>>7)&1)==v) by(bit_vector) requires r&128==(v<<7)&128,v<=1;
            assert(word_layout(k)==(128u32,7u32));
            assert(word_observed(k,r)==v);
            assert(r & !128u32==old & !128u32);
            r
        },
        WordAttr::Clock=>{
            let r=pack(old,0x7fffffff,v);
            assert(r&0x7fffffff==v) by(bit_vector) requires r&0x7fffffff==v&0x7fffffff,v<=0x7fffffff;
            assert(word_layout(k)==(0x7fffffffu32,0u32));
            assert(word_observed(k,r)==v);
            assert(r & !0x7fffffffu32==old & !0x7fffffffu32);
            r
        },
        WordAttr::CondShared=>{
            let r=pack(old,0x80000000,v<<31);
            assert(r>>31==v) by(bit_vector)
                requires r&0x80000000==(v<<31)&0x80000000,v<=1;
            assert(word_layout(k)==(0x80000000u32,31u32));
            assert(word_observed(k,r)==v);
            assert(r & !0x80000000u32==old & !0x80000000u32);
            r
        },
        WordAttr::BarrierShared=>{
            let r=v<<31;
            assert((v==0 && r==0)||(v==1 && r!=0)) by(bit_vector) requires v<=1,r==v<<31;
            assert(word_layout(k)==(0xffffffffu32,31u32));
            assert(word_observed(k,r)==v);
            assert((r & !0xffffffffu32)==(old & !0xffffffffu32)) by(bit_vector);
            assert((old & !0xffffffffu32) | ((v << 31u32) & 0xffffffffu32) == v << 31u32) by(bit_vector);
            r
        },
    }
}

#[inline(always)]
fn word_admit(k:WordAttr,n:i32,probe:i32)->(r:i32)
    ensures
        r==if matches!(k,WordAttr::Protocol) && n==2 {95i32}
           else if !admitted_word(k,n){22i32}
           else if n==1 && matches!(k,WordAttr::Protocol|WordAttr::Robust){probe}
           else {0i32},
        r==0 ==> admitted_word(k,n)
{
    match k {
        WordAttr::Protocol if n==2=>95,
        WordAttr::Kind if !field_ok(n,2)=>22,
        WordAttr::Clock if !clock_ok(n)=>22,
        WordAttr::Kind|WordAttr::Clock=>0,
        _ if !field_ok(n,1)=>22,
        WordAttr::Protocol if n==1=>probe,
        WordAttr::Robust if n==1=>probe,
        _=>0,
    }
}

#[inline(always)]
pub fn update_word(w:&mut u32,k:WordAttr,n:i32,probe:i32)->(r:i32)
    ensures
        r==if matches!(k,WordAttr::Protocol) && n==2 {95i32}
           else if !admitted_word(k,n){22i32}
           else if n==1 && matches!(k,WordAttr::Protocol|WordAttr::Robust){probe}
           else {0i32},
        *final(w) == if r==0 {updated_word(*old(w),k,n)} else {*old(w)},
        r==0 ==> word_observed(k,*final(w))==n as u32 &&
                    *final(w) & !word_layout(k).0 == *old(w) & !word_layout(k).0,
        r==0 && matches!(k,WordAttr::BarrierShared) ==> *final(w)==(n as u32)<<31
{
    let status=word_admit(k,n,probe);
    if status==0 {*w=encode_word(*w,k,n);}
    status
}

#[inline(always)]
fn initialized_image(s:usize,g:usize,stack_from_elf:usize)->(a:ThreadAttr)
    requires 131072<=stack_from_elf<=8388608
    ensures
        a.stack==if s>=stack_from_elf{s}else{stack_from_elf},a.guard_size==g,a.end==0,
        a.detach==0,a.inherit==0,a.policy==0,a.priority==0,
        a.reserved@==seq![0i32,0,0,0]
{init_thread(s.max(stack_from_elf),g)}

fn stack_default(headers: Tracked<vstd::raw_ptr::IsExposed>) -> (stack: usize)
    ensures 131072 <= stack <= 8388608,
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let (phdr_addr, count, step) = (auxv::find(3).0, auxv::find(5).0, auxv::find(4).0);
    let mut stack: usize = 131072;
    if phdr_addr == 0 || step != 56 || count > u16::MAX as usize { return stack; }
    let n = table_bytes(count);
    if phdr_addr.checked_add(n).is_none() { return stack; }
    let data = vstd::raw_ptr::with_exposed_provenance::<u8>(phdr_addr, headers);
    proof { caller::layouts(); }
    // SAFETY: AT_PHDR and AT_PHNUM describe the mapped ELF64 table (E7).
    let cells = unsafe { caller::show(data, n) };
    let byte = |at: usize| -> u8
        requires at < n,
    { *header_byte(data, at, Ghost(n as int), cells) };
    let mut i: usize = 0;
    while i < count
        invariant i <= count <= 65535, n == 56 * count, 131072 <= stack <= 8388608,
                  forall|at: usize| at < n ==> #[trigger] byte.requires((at,)),
        decreases count - i,
    {
        // Both targets are little-endian. No alignment is required for the loads.
        let off = table_offset(i, count);
        let kind = u32::from_le_bytes([byte(off), byte(off+1), byte(off+2), byte(off+3)]);
        let j = off + 40;
        assert(j + 7 < n);
        let sz = u64::from_le_bytes([byte(j), byte(j+1), byte(j+2), byte(j+3),
                                    byte(j+4), byte(j+5), byte(j+6), byte(j+7)]);
        stack = default_stack(stack, kind, sz as usize);
        i += 1;
    }
    stack
}

// Atomic word avoids half-publication, lock inheritance at fork, and a new
// external pthread dependency. Its only writers use verified default_word.
exec static DEFAULT_OVERRIDE: AtomicU64 = AtomicU64::new(8192 * 16777216 + 131072);
#[inline(never)]
pub fn live_defaults(headers: Tracked<vstd::raw_ptr::IsExposed>) -> (a: ThreadAttr)
    ensures a.stack >= 131072, a.end == 0, a.detach == 0, a.inherit == 0,
            a.policy == 0, a.priority == 0, a.reserved@ == seq![0i32,0,0,0],
{
    // Safety does not depend on a range invariant for the atomic snapshot.
    let (s, g) = default_parts(DEFAULT_OVERRIDE.load(Ordering::Acquire));
    initialized_image(s, g, stack_default(headers))
}
}

#[inline]
pub fn set_defaults(a: &ThreadAttr) -> i32 {
    if !normal_default(a) {
        return 22;
    }
    let mut old = DEFAULT_OVERRIDE.load(Ordering::Acquire);
    loop {
        let (s, g) = default_parts(old);
        let (s, g) = merge_defaults(s, g, a.stack, a.guard_size);
        let next = default_word(s, g);
        if next == old {
            return 0;
        }
        match DEFAULT_OVERRIDE.compare_exchange_weak(old, next, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => return 0,
            Err(new) => old = new,
        }
    }
}

// The bounded harness replaces only the kernel answer, and sets both caches.
#[cfg(kani)]
pub use probes::{PI, ROBUST, raw};
#[cfg(not(kani))]
use probes::{PI, ROBUST, raw};

// Observe the call's actual local objects before the stub sees their operands.
#[cfg(kani)]
pub static PI_SLOT: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
#[cfg(kani)]
pub static ROBUST_SLOTS: [core::sync::atomic::AtomicUsize; 2] =
    [const { core::sync::atomic::AtomicUsize::new(0) }; 2];

mod probes {
    use super::*;
    #[inline(always)]
    pub fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
        let out;
        unsafe {
            #[cfg(target_arch = "x86_64")]
            asm!("syscall",inlateout("rax") n=>out,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,lateout("rcx")_,lateout("r11")_,options(nostack));
            #[cfg(target_arch = "aarch64")]
            {
                out = arch::syscall(
                    arch::Word::word(n),
                    arch::Word::word(a),
                    arch::Word::word(b),
                    arch::Word::word(c),
                    arch::Word::word(d),
                    0,
                    0,
                ) as _;
            }
        }
        out
    }
    pub static PI: AtomicI32 = AtomicI32::new(-1);
    pub static ROBUST: AtomicI32 = AtomicI32::new(-1);
}
verus! {
// The cache can see any word. Only a miss may invoke the kernel callback.
fn cached(cell: &AtomicI32, probe: impl FnOnce() -> usize) -> (r: i32)
    requires probe.requires(()),
    ensures r >= 0,
{
    let p = cell.load(Ordering::Relaxed);
    if p >= 0 {
        return p;
    }
    let p = kernel_error(probe());
    cell.store(p, Ordering::Relaxed);
    p
}
}

#[inline]
pub fn protocol_probe(n: i32) -> i32 {
    if n == 1 {
        cached(&PI, || {
            let mut local = 0u32;
            #[cfg(kani)]
            PI_SLOT.store((&raw mut local).addr(), Ordering::Relaxed);
            raw(202, &raw mut local as usize, 6, 0, 0)
        })
    } else {
        0
    }
}

#[inline]
pub fn robust_probe(n: i32) -> i32 {
    if n == 1 {
        cached(&ROBUST, || {
            let (mut head, mut len) = (0usize, 0usize);
            #[cfg(kani)]
            {
                ROBUST_SLOTS[0].store((&raw mut head).addr(), Ordering::Relaxed);
                ROBUST_SLOTS[1].store((&raw mut len).addr(), Ordering::Relaxed);
            }
            raw(274, 0, &raw mut head as usize, &raw mut len as usize, 0)
        })
    } else {
        0
    }
}
