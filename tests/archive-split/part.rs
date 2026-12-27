//! part.S through the assembler of rustc, which makes the units. The one of GNU for AArch64
//! replaces a private symbol by its section and an addend, which GNU ld does not add in the table.
#![no_std]
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!(env!("PART")), options(att_syntax, raw));
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(include_str!(env!("PART")), options(raw));
