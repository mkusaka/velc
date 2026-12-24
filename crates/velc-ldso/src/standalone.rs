#![no_std]
//! The dynamic linker of the native runtime: program interpreter, `ldd`,
//! dlopen and object queries. It is linked into `libc.so` only.
mod api;
mod load;
mod lookup;
mod object;
mod plan;
mod reloc;
mod run;
mod start;
mod state;
