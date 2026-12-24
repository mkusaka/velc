//! Pinned Linux LP64 legacy ulimit, expressed via self-only RLIMIT_FSIZE.
use core::{
    arch::global_asm,
    ffi::{c_int, c_long},
    mem::MaybeUninit,
};
use vstd::prelude::*;

const RLIMIT_FSIZE: c_int = 1;

#[repr(C)]
struct Limit {
    cur: u64,
    max: u64,
}
const _: () =
    assert!(size_of::<c_long>() == 8 && size_of::<Limit>() == 16 && align_of::<Limit>() == 8);

unsafe extern "C" {
    fn getrlimit(resource: c_int, out: *mut Limit) -> c_int;
    fn setrlimit(resource: c_int, input: *const Limit) -> c_int;
}

// SysV x86-64: first fixed int is in edi, first variadic long in rsi.
// Non-setting commands require no variadic argument or register save area.
#[cfg(target_arch = "x86_64")]
global_asm!(
    ".pushsection .text.ulimit,\"ax\",@progbits",
    ".globl ulimit",
    ".type ulimit,@function",
    ".hidden __velc_ulimit",
    "ulimit:",
    "cmp edi, 2",
    "je 2f",
    "xor esi, esi",
    "2:",
    "jmp __velc_ulimit",
    ".size ulimit,.-ulimit",
    ".popsection",
);
#[cfg(target_arch = "aarch64")]
global_asm!(
    ".pushsection .text.ulimit,\"ax\",%progbits",
    ".globl ulimit",
    ".type ulimit,%function",
    ".hidden __velc_ulimit",
    "ulimit:",
    "cmp w0, #2",
    "csel x1, x1, xzr, eq",
    "b __velc_ulimit",
    ".size ulimit,.-ulimit",
    ".popsection",
);

verus! {
const UL_SETFSIZE: i32 = 2;
#[inline(always)]
fn takes_value(cmd:i32)->(r:bool)
    ensures r==(cmd==2)
{cmd==UL_SETFSIZE}

#[inline(always)]
fn scale(value:i64)->(r:u64)
    ensures r as int == (512*value as int)%18446744073709551616,
            r as int % 512 == 0
{
    let unsigned = if value>=0 {value as u64}else{u64::MAX-(-(value+1)) as u64};
    let low = unsigned % 36028797018963968u64;
    let r = low*512;
    proof {
        use vstd::arithmetic::div_mod::{lemma_fundamental_div_mod,lemma_fundamental_div_mod_converse};
        assert(unsigned as int==value as int+if value<0 {18446744073709551616int}else{0int});
        lemma_fundamental_div_mod(unsigned as int,36028797018963968);
        let q=unsigned as int / 36028797018963968;
        let signed_q=q-if value<0 {512int}else{0int};
        assert(512*value as int==18446744073709551616*signed_q+r as int);
        lemma_fundamental_div_mod_converse(512*value as int,18446744073709551616,signed_q,r as int);
        lemma_fundamental_div_mod_converse(r as int,512,low as int,0);
    }
    r
}

#[inline(always)]
fn blocks(bytes:u64)->(r:i64)
    ensures r as int == bytes as int / 512, 0<=r<36028797018963968
{ (bytes/512) as i64 }
}

#[unsafe(no_mangle)]
extern "C" fn __velc_ulimit(cmd: c_int, value: c_long) -> c_long {
    let mut limit = MaybeUninit::<Limit>::uninit();
    if unsafe { getrlimit(RLIMIT_FSIZE, limit.as_mut_ptr()) } != 0 {
        // Reference C does not check this failure and can read an
        // uninitialized value. This runtime fails closed instead.
        return -1;
    }
    let mut limit = unsafe { limit.assume_init() };
    if takes_value(cmd) {
        limit.cur = scale(value);
        if unsafe { setrlimit(RLIMIT_FSIZE, &raw const limit) } != 0 {
            return -1;
        }
    }
    blocks(limit.cur)
}
