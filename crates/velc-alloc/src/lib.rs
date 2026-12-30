#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
mod allocator;
mod block;
mod blocks;
#[cfg(verus_keep_ghost)]
use block::Rest;
use velc_base::errno;
mod guarded;
mod memory;
mod plan;
mod pool;
mod pool_logic;
mod resize_tx;
mod usable;

// Private C names for definitions in allocator.rs, without their ghost
// arguments. A program's replacement allocator does not override them.
pub mod private {
    unsafe extern "C" {
        /// Null or a fresh block of `size` bytes, owned by the caller.
        #[link_name = "__velc_malloc"]
        pub fn malloc(size: usize) -> *mut core::ffi::c_void;
        /// Null or a live block from this allocator. Give back the whole block once.
        #[link_name = "__velc_free"]
        pub fn free(at: *mut core::ffi::c_void);
        #[cfg(test)]
        #[link_name = "__velc_realloc"]
        pub(crate) fn realloc(p: *mut core::ffi::c_void, size: usize) -> *mut core::ffi::c_void;
    }
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __velc_malloc",
    ".weak malloc",
    ".type malloc, @function",
    ".set malloc, __velc_malloc",
    ".hidden __velc_free",
    ".globl free",
    ".type free, @function",
    ".set free, __velc_free",
    ".hidden __velc_calloc",
    ".globl calloc",
    ".type calloc, @function",
    ".set calloc, __velc_calloc",
    ".hidden __velc_realloc",
    ".globl realloc",
    ".type realloc, @function",
    ".set realloc, __velc_realloc",
    ".hidden __velc_reallocarray",
    ".globl reallocarray",
    ".type reallocarray, @function",
    ".set reallocarray, __velc_reallocarray",
    ".hidden __velc_aligned_alloc",
    ".globl aligned_alloc",
    ".type aligned_alloc, @function",
    ".set aligned_alloc, __velc_aligned_alloc",
    ".hidden __velc_memalign",
    ".globl memalign",
    ".type memalign, @function",
    ".set memalign, __velc_memalign",
    ".hidden __velc_valloc",
    ".globl valloc",
    ".type valloc, @function",
    ".set valloc, __velc_valloc",
    ".hidden __velc_posix_memalign",
    ".globl posix_memalign",
    ".type posix_memalign, @function",
    ".set posix_memalign, __velc_posix_memalign",
    ".hidden __velc_malloc_usable_size",
    ".globl malloc_usable_size",
    ".type malloc_usable_size, @function",
    ".set malloc_usable_size, __velc_malloc_usable_size",
);
