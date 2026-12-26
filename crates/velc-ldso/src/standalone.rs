#![no_std]
//! The dynamic linker of the native runtime: program interpreter, `ldd`,
//! dlopen and object queries. It is linked into `libc.so` only.
mod api;
mod load;
mod lookup;
mod mapping;
mod memory;
mod object;
mod paths;
mod plan;
mod records;
mod reloc;
mod relr;
mod run;
mod shelf;
mod start;
mod state;
mod stores;
mod tables;
