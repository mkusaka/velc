#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    mem::{align_of, offset_of, size_of},
    sync::atomic::{AtomicI32, AtomicU64, Ordering},
};
use vstd::prelude::*;

verus! {
#[repr(C)]
pub struct ThreadAttr {
    stack: usize,
    guard: usize,
    end: usize,
    detach: i32,
    inherit: i32,
    policy: i32,
    priority: i32,
    reserved: [i32; 4],
}
}
const _: () = assert!(
    offset_of!(ThreadAttr, stack) == 0
        && offset_of!(ThreadAttr, guard) == 8
        && offset_of!(ThreadAttr, inherit) == 28
        && offset_of!(ThreadAttr, policy) == 32
        && size_of::<ThreadAttr>() == 56
        && align_of::<ThreadAttr>() == 8
        && offset_of!(ThreadAttr, end) == 16
        && offset_of!(ThreadAttr, detach) == 24
        && offset_of!(ThreadAttr, priority) == 36
        && offset_of!(ThreadAttr, reserved) == 40
);

unsafe extern "C" {
    fn __getauxval(key: usize) -> usize;
    fn __errno_location() -> *mut i32;
}
verus! {
fn init_thread(stack:usize,guard:usize)->(a:ThreadAttr)
 requires 131072<=stack<=8388608,8192<=guard<=1048576
 ensures a.stack==stack, a.guard==guard, a.end==0, a.detach==0,
 a.inherit==0, a.policy==0, a.priority==0, a.reserved@ == seq![0i32,0,0,0]
{ThreadAttr{stack,guard,end:0,detach:0,inherit:0,policy:0,priority:0,reserved:[0;4]}}

fn normal_default(a:&ThreadAttr)->(ok:bool)
 ensures ok==(a.end==0 && a.detach==0 && a.inherit==0 && a.policy==0 &&
      a.priority==0 && a.reserved[0]==0 && a.reserved[1]==0 && a.reserved[2]==0 && a.reserved[3]==0)
{a.end==0 && a.detach==0 && a.inherit==0 && a.policy==0 && a.priority==0 &&
    a.reserved[0]==0 && a.reserved[1]==0 && a.reserved[2]==0 && a.reserved[3]==0}

fn default_parts(word:u64)->(p:(usize,usize))
 requires word<17592202821632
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

fn init_word()->(r:(u32,i32))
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

fn get_scope()->(r:(i32,i32))
 ensures r==(0i32,0i32)
{(0,0)}

fn get_stack(a:&ThreadAttr)->(r:(i32,usize,usize))
 ensures
   a.end==0 ==> r==(22i32,0usize,0usize),
   a.end!=0 ==> r.0==0 && r.2==a.stack
     && r.1 as int==if a.end>=a.stack {a.end as int-a.stack as int}
         else {a.end as int-a.stack as int+usize::MAX as int+1}
{
 if a.end==0 {(22,0,0)}else{(0,modular_sub(a.end,a.stack),a.stack)}
}

fn read_guard(a:&ThreadAttr)->(r:(usize,i32))
 ensures r.0==a.guard, r.1==0
{(a.guard,0)}

fn read_stack(a:&ThreadAttr)->(r:(usize,i32))
 ensures r.0==a.stack, r.1==0
{(a.stack,0)}

fn decode_mutex_type(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Kind,w), r.0>=0, r.0 as u32 == w%4, r.1==0
{
 assert((w&3) == w%4) by(bit_vector);
 ((w&3) as i32,0)
}

fn decode_mutex_robust(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Robust,w), r.0>=0, r.0 as u32 == (w/4)%2, r.1==0
{
 assert(((w>>2)&1) == (w/4)%2) by(bit_vector);
 (((w>>2)&1) as i32,0)
}

fn decode_mutex_protocol(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Protocol,w), r.0>=0, r.0 as u32 == (w/8)%2, r.1==0
{
 assert(((w>>3)&1) == (w/8)%2) by(bit_vector);
 (((w>>3)&1) as i32,0)
}

fn decode_mutex_shared(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Shared,w), r.0>=0, r.0 as u32 == (w/128)%2, r.1==0
{
 assert(((w>>7)&1) == (w/128)%2) by(bit_vector);
 (((w>>7)&1) as i32,0)
}

fn decode_cond_clock(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::Clock,w), r.0>=0, r.0 as u32 == w%0x80000000, r.1==0
{
 assert((w&0x7fffffff) == w%0x80000000) by(bit_vector);
 ((w&0x7fffffff) as i32,0)
}

fn decode_cond_shared(w:u32)->(r:(i32,i32))
 ensures r.0 as u32==word_observed(WordAttr::CondShared,w), r.0>=0, r.0 as u32 == w/0x80000000, r.1==0
{
 assert((w>>31) == w/0x80000000) by(bit_vector);
 ((w>>31) as i32,0)
}

fn decode_barrier_shared(w:u32)->(r:(i32,i32))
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

fn scope_result(n:i32)->(r:i32)
 ensures r==if n==0 {0i32}else if n==1{95i32}else{22i32}
{match n {0=>0,1=>95,_=>22}}

fn pack(old:u32,mask:u32,new:u32)->(r:u32)
 ensures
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
spec fn stable_head(a:&ThreadAttr,b:&ThreadAttr)->bool {
    a.stack==b.stack && a.guard==b.guard && a.end==b.end && a.reserved@==b.reserved@
}
#[derive(Clone,Copy)]
enum IntAttr { Detach, Inherit, Policy, Priority }

spec fn int_observed(a:&ThreadAttr,k:IntAttr)->i32 {
    match k {IntAttr::Detach=>a.detach,IntAttr::Inherit=>a.inherit,
        IntAttr::Policy=>a.policy,IntAttr::Priority=>a.priority}
}
#[inline(always)]
fn read_int_attr(a:&ThreadAttr,k:IntAttr)->(r:(i32,i32))
    ensures r.0==int_observed(a,k),r.1==0
{
    (match k {IntAttr::Detach=>a.detach,IntAttr::Inherit=>a.inherit,
        IntAttr::Policy=>a.policy,IntAttr::Priority=>a.priority},0)
}

#[inline(always)]
fn set_int_attr(a:&mut ThreadAttr,field:IntAttr,n:i32)->(r:i32)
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
spec fn stable_tail(a:&ThreadAttr,b:&ThreadAttr)->bool {
    a.detach==b.detach && a.inherit==b.inherit && a.policy==b.policy &&
    a.priority==b.priority && a.reserved@==b.reserved@
}
#[inline(always)]
fn set_guard(a:&mut ThreadAttr,n:usize)->(r:i32)
    ensures
      r==if n<=usize::MAX/8 {0i32}else{22i32},
      final(a).guard==if r==0 {n}else{old(a).guard},
      final(a).stack==old(a).stack && final(a).end==old(a).end && stable_tail(old(a),final(a))
{
    if !guard_ok(n) {return 22;}
    a.guard=n;
    0
}
spec fn wrap_add(a:usize,b:usize)->int {
    if a as int+b as int<=usize::MAX as int {a as int+b as int}else{a as int+b as int-usize::MAX as int-1}
}
#[inline(always)]
fn set_stack(a:&mut ThreadAttr,addr:Option<usize>,n:usize)->(r:i32)
    ensures
      r==if 2048<=n && n as int<=2048+(usize::MAX/4) as int{0i32}else{22i32},
      final(a).guard==old(a).guard && stable_tail(old(a),final(a)),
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
enum WordAttr { Kind, Robust, Protocol, Shared, Clock, CondShared, BarrierShared }
spec fn word_layout(k:WordAttr)->(u32,u32) {
    match k {
        WordAttr::Kind=>(3,0),WordAttr::Robust=>(4,2),WordAttr::Protocol=>(8,3),
        WordAttr::Shared=>(128,7),WordAttr::Clock=>(0x7fffffff,0),
        WordAttr::CondShared=>(0x80000000,31),WordAttr::BarrierShared=>(0xffffffff,31),
    }
}
spec fn word_observed(k:WordAttr,word:u32)->u32 {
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

spec fn admitted_word(k:WordAttr,n:i32)->bool {
    match k {
        WordAttr::Kind=>0<=n<=2,
        WordAttr::Clock=>n>=0 && n!=2 && n!=3,
        _=>0<=n<=1,
    }
}
#[inline(always)]
fn encode_word(old:u32,k:WordAttr,n:i32)->(r:u32)
    requires admitted_word(k,n)
    ensures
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
fn update_word(w:&mut u32,k:WordAttr,n:i32,probe:i32)->(r:i32)
    ensures
        r==if matches!(k,WordAttr::Protocol) && n==2 {95i32}
           else if !admitted_word(k,n){22i32}
           else if n==1 && matches!(k,WordAttr::Protocol|WordAttr::Robust){probe}
           else {0i32},
        r!=0 ==> *final(w)==*old(w),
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
    requires 131072<=s<=8388608,8192<=g<=1048576,131072<=stack_from_elf<=8388608
    ensures
        a.stack==if s>=stack_from_elf{s}else{stack_from_elf},a.guard==g,a.end==0,
        a.detach==0,a.inherit==0,a.policy==0,a.priority==0,
        a.reserved@==seq![0i32,0,0,0]
{init_thread(s.max(stack_from_elf),g)}

}

fn stack_default() -> usize {
    // Entry establishes a mapped native ELF64 PHDR table on this static target.
    // Read only p_type (0) and p_memsz (40), stepping by e_phentsize=56.
    let e = unsafe { __errno_location() };
    let saved = unsafe { e.read() };
    let (address, count, step) = unsafe { (__getauxval(3), __getauxval(5), __getauxval(4)) };
    unsafe { e.write(saved) };
    let mut stack = 131072;
    if address == 0
        || step != 56
        || count > u16::MAX as usize
        || address.checked_add(table_bytes(count)).is_none()
    {
        return stack;
    }
    let base = ptr_at(address);
    for i in 0..count {
        unsafe {
            let ph = base.add(table_offset(i, count));
            stack = default_stack(
                stack,
                ph.cast::<u32>().read_unaligned(),
                ph.add(40).cast::<usize>().read_unaligned(),
            );
        }
    }
    stack
}
fn ptr_at(address: usize) -> *const u8 {
    core::ptr::with_exposed_provenance(address)
}

// Atomic word avoids half-publication, lock inheritance at fork, and a new
// external pthread dependency. Its only writers use verified default_word.
static DEFAULT_OVERRIDE: AtomicU64 = AtomicU64::new(8192 * 16777216 + 131072);
fn live_defaults() -> ThreadAttr {
    let (s, g) = default_parts(DEFAULT_OVERRIDE.load(Ordering::Acquire));
    initialized_image(s, g, stack_default())
}
#[unsafe(no_mangle)]
/// # Safety
/// Input names a writable native attribute object.
#[unsafe(link_section = ".text.velc.pthread_attr_init")]
pub unsafe extern "C" fn pthread_attr_init(a: *mut ThreadAttr) -> i32 {
    unsafe { a.write(live_defaults()) };
    0
}
/// `pthread_attr_init` for `thrd_create`: a program of ISO C may have a function of that name.
/// # Safety
/// Input names a writable native attribute object.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_attr_init(a: *mut ThreadAttr) -> i32 {
    unsafe { a.write(live_defaults()) };
    0
}
core::arch::global_asm!(".hidden __velc_attr_init");
/// # Safety
/// Input names a writable native attribute object.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_getattr_default_np")]
pub unsafe extern "C" fn pthread_getattr_default_np(a: *mut ThreadAttr) -> i32 {
    unsafe {
        a.write(live_defaults());
    }
    0
}
/// # Safety
/// Input names a complete readable initialized native attribute object,
/// not mutated concurrently by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setattr_default_np(a: *const ThreadAttr) -> i32 {
    let a = unsafe { &*a };
    if !normal_default(a) {
        return 22;
    }
    let mut old = DEFAULT_OVERRIDE.load(Ordering::Acquire);
    loop {
        let (s, g) = default_parts(old);
        let (s, g) = merge_defaults(s, g, a.stack, a.guard);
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

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_attr_destroy")]
pub extern "C" fn pthread_attr_destroy(_a: *mut ThreadAttr) -> (r:i32)
    ensures r==0
{0}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_mutexattr_destroy")]
pub extern "C" fn pthread_mutexattr_destroy(_a: *mut u32) -> (r:i32)
    ensures r==0
{0}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_condattr_destroy")]
pub extern "C" fn pthread_condattr_destroy(_a: *mut u32) -> (r:i32)
    ensures r==0
{0}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_barrierattr_destroy")]
pub extern "C" fn pthread_barrierattr_destroy(_a: *mut u32) -> (r:i32)
    ensures r==0
{0}
}

macro_rules! thread_attr_getter {
    ($get:ident,$read:ident,$ty:ty) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nThe attribute is initialized and the separate output is writable."]
        pub unsafe extern "C" fn $get(a: *const ThreadAttr, out: *mut $ty) -> i32 {
            let (value, result) = $read(unsafe { &*a });
            unsafe { out.write(value) };
            result
        }
    };
}
macro_rules! thread_int_setter {
    ($set:ident,$kind:ident) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nThe attribute is initialized, writable and exclusively borrowed."]
        pub unsafe extern "C" fn $set(a: *mut ThreadAttr, n: i32) -> i32 {
            set_int_attr(unsafe { &mut *a }, IntAttr::$kind, n)
        }
    };
}
thread_attr_getter!(pthread_attr_getguardsize, read_guard, usize);
macro_rules! thread_int_getter {
    ($get:ident,$kind:ident) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nThe native attribute is initialized and a separate output slot is writable."]
        pub unsafe extern "C" fn $get(a:*const ThreadAttr,out:*mut i32)->i32{
            let (v,r)=read_int_attr(unsafe{&*a},IntAttr::$kind);
            unsafe {out.write(v)};
            r
        }
    };
}
thread_int_getter!(pthread_attr_getdetachstate, Detach);
thread_int_getter!(pthread_attr_getinheritsched, Inherit);
thread_int_getter!(pthread_attr_getschedpolicy, Policy);
thread_int_setter!(pthread_attr_setdetachstate, Detach);
thread_int_setter!(pthread_attr_setinheritsched, Inherit);
thread_int_setter!(pthread_attr_setschedpolicy, Policy);
/// # Safety
/// The attribute is initialized, writable and exclusively borrowed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_attr_setguardsize(a: *mut ThreadAttr, n: usize) -> i32 {
    set_guard(unsafe { &mut *a }, n)
}
#[unsafe(no_mangle)]
/// # Safety
/// Both operands point to valid native objects, with writable sched_param.
pub unsafe extern "C" fn pthread_attr_getschedparam(a: *const ThreadAttr, out: *mut i32) -> i32 {
    let (value, result) = read_int_attr(unsafe { &*a }, IntAttr::Priority);
    unsafe { out.write(value) };
    result
}
#[unsafe(no_mangle)]
/// # Safety
/// Both operands point to valid native objects, with writable attribute.
pub unsafe extern "C" fn pthread_attr_setschedparam(a: *mut ThreadAttr, param: *const i32) -> i32 {
    let n = unsafe { param.read() };
    set_int_attr(unsafe { &mut *a }, IntAttr::Priority, n)
}
#[unsafe(no_mangle)]
pub extern "C" fn pthread_attr_setscope(_a: *mut ThreadAttr, n: i32) -> i32 {
    scope_result(n)
}
#[unsafe(no_mangle)]
/// # Safety
/// Scope output must be writable.
pub unsafe extern "C" fn pthread_attr_getscope(_a: *const ThreadAttr, out: *mut i32) -> i32 {
    let (value, result) = get_scope();
    unsafe { out.write(value) };
    result
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized attribute and all writable outputs are valid native objects.
pub unsafe extern "C" fn pthread_attr_getstack(
    a: *const ThreadAttr,
    addr: *mut *mut u8,
    size: *mut usize,
) -> i32 {
    let (status, base, n) = get_stack(unsafe { &*a });
    if status == 0 {
        unsafe {
            size.write(n);
            addr.write(core::ptr::with_exposed_provenance_mut(base));
        }
    }
    status
}
#[unsafe(no_mangle)]
/// # Safety
/// Initialized attribute and the writable output must be valid native objects.
pub unsafe extern "C" fn pthread_attr_getstacksize(a: *const ThreadAttr, size: *mut usize) -> i32 {
    let (value, result) = read_stack(unsafe { &*a });
    unsafe { size.write(value) };
    result
}
#[unsafe(no_mangle)]
/// # Safety
/// The attribute is initialized and writable; the supplied stack is not dereferenced.
pub unsafe extern "C" fn pthread_attr_setstack(a: *mut ThreadAttr, addr: *mut u8, n: usize) -> i32 {
    set_stack(unsafe { &mut *a }, Some(addr.expose_provenance()), n)
}
#[unsafe(no_mangle)]
/// # Safety
/// The attribute is initialized and writable.
pub unsafe extern "C" fn pthread_attr_setstacksize(a: *mut ThreadAttr, n: usize) -> i32 {
    set_stack(unsafe { &mut *a }, None, n)
}

macro_rules! word_init {
    ($fn:ident, $own_section:literal) => {
        #[unsafe(no_mangle)]
        #[unsafe(link_section = $own_section)]
        #[doc = "# Safety\nThe output must name a writable 4-byte attribute."]
        pub unsafe extern "C" fn $fn(a: *mut u32) -> i32 {
            let (value, result) = init_word();
            unsafe { a.write(value) };
            result
        }
    };
}
word_init!(pthread_condattr_init, ".text.velc.pthread_condattr_init");
word_init!(pthread_mutexattr_init, ".text.velc.pthread_mutexattr_init");
word_init!(
    pthread_barrierattr_init,
    ".text.velc.pthread_barrierattr_init"
);

macro_rules! getter {
    ($fn:ident,$extract:expr) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nBoth operands must name valid native objects, with writable output."]
        pub unsafe extern "C" fn $fn(a: *const u32, out: *mut i32) -> i32 {
            let (value, result) = ($extract)(unsafe { a.read() });
            unsafe { out.write(value) };
            result
        }
    };
}
getter!(pthread_mutexattr_gettype, decode_mutex_type);
getter!(pthread_mutexattr_getrobust, decode_mutex_robust);
getter!(pthread_mutexattr_getprotocol, decode_mutex_protocol);
getter!(pthread_mutexattr_getpshared, decode_mutex_shared);
getter!(pthread_condattr_getclock, decode_cond_clock);
getter!(pthread_condattr_getpshared, decode_cond_shared);
getter!(pthread_barrierattr_getpshared, decode_barrier_shared);

macro_rules! word_setter {
    ($fn:ident,$kind:ident) => {
        #[unsafe(no_mangle)]
        #[doc = "# Safety\nThe attribute must be initialized and exclusively writable."]
        pub unsafe extern "C" fn $fn(a: *mut u32, n: i32) -> i32 {
            update_word(unsafe { &mut *a }, WordAttr::$kind, n, 0)
        }
    };
}
word_setter!(pthread_mutexattr_settype, Kind);
word_setter!(pthread_mutexattr_setpshared, Shared);
word_setter!(pthread_condattr_setclock, Clock);
word_setter!(pthread_condattr_setpshared, CondShared);
word_setter!(pthread_barrierattr_setpshared, BarrierShared);

fn raw(n: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let out;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax") n=>out,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                0,
                0,
            ) as _;
        }
    }
    out
}
static PI: AtomicI32 = AtomicI32::new(-1);
static ROBUST: AtomicI32 = AtomicI32::new(-1);
fn cached(cell: &AtomicI32, probe: impl FnOnce() -> usize) -> i32 {
    let p = cell.load(Ordering::Relaxed);
    if p >= 0 {
        return p;
    }
    let p = kernel_error(probe());
    cell.store(p, Ordering::Relaxed);
    p
}
#[unsafe(no_mangle)]
/// # Safety
/// The attribute must be initialized and writable. PI capability is probed on a private futex.
pub unsafe extern "C" fn pthread_mutexattr_setprotocol(a: *mut u32, n: i32) -> i32 {
    let probe = if n == 1 {
        cached(&PI, || {
            let mut local = 0u32;
            raw(202, &raw mut local as usize, 6, 0, 0)
        })
    } else {
        0
    };
    update_word(unsafe { &mut *a }, WordAttr::Protocol, n, probe)
}
#[unsafe(no_mangle)]
/// # Safety
/// The attribute must be initialized and exclusively writable.
pub unsafe extern "C" fn pthread_mutexattr_setrobust(a: *mut u32, n: i32) -> i32 {
    let probe = if n == 1 {
        cached(&ROBUST, || {
            let (mut head, mut len) = (0usize, 0usize);
            raw(274, 0, &raw mut head as usize, &raw mut len as usize, 0)
        })
    } else {
        0
    };
    update_word(unsafe { &mut *a }, WordAttr::Robust, n, probe)
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/pattr.rs"]
mod bounded;
