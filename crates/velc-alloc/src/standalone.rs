#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
#[macro_use]
#[path = "../../velc-contract/src/lib.rs"]
mod contracts;
mod allocator;
mod block;
#[path = "../../velc-contract/src/blocks.rs"]
mod blocks;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[cfg(verus_keep_ghost)]
use block::Rest;
mod guarded;
mod memory;
mod plan;
mod pool;
mod pool_logic;
mod resize_tx;
#[path = "../../velc-lock/src/lib.rs"]
mod sleeping;
mod usable;

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __velc_malloc",
    ".weak malloc",
    ".type malloc, @function",
    ".set malloc, __velc_malloc",
    ".hidden __velc_free",
    ".weak free",
    ".type free, @function",
    ".set free, __velc_free",
    ".hidden __velc_calloc",
    ".weak calloc",
    ".type calloc, @function",
    ".set calloc, __velc_calloc",
    ".hidden __velc_realloc",
    ".weak realloc",
    ".type realloc, @function",
    ".set realloc, __velc_realloc",
    ".hidden __velc_reallocarray",
    ".weak reallocarray",
    ".type reallocarray, @function",
    ".set reallocarray, __velc_reallocarray",
    ".hidden __velc_aligned_alloc",
    ".weak aligned_alloc",
    ".type aligned_alloc, @function",
    ".set aligned_alloc, __velc_aligned_alloc",
    ".hidden __velc_memalign",
    ".weak memalign",
    ".type memalign, @function",
    ".set memalign, __velc_memalign",
    ".hidden __velc_valloc",
    ".weak valloc",
    ".type valloc, @function",
    ".set valloc, __velc_valloc",
    ".hidden __velc_posix_memalign",
    ".weak posix_memalign",
    ".type posix_memalign, @function",
    ".set posix_memalign, __velc_posix_memalign",
    ".hidden __velc_malloc_usable_size",
    ".weak malloc_usable_size",
    ".type malloc_usable_size, @function",
    ".set malloc_usable_size, __velc_malloc_usable_size",
);

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
