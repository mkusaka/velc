//! What one unit of velc may take for granted about a function of another one.
//!
//! Every function here has one entry: its type, whether it is safe, and its
//! contract. The entry is a macro, because each unit is compiled alone and both
//! sides need the same text:
//!
//! - `linked! { name }` in a unit that calls the function declares the C symbol and
//!   gives Verus the contract as an assumption;
//! - `defined! { name }` in the unit that has the function makes rustc compare the
//!   type, the ABI and the safety, and makes Verus prove the contract for it.
//!
//! An entry with `requires` is an `unsafe fn` on both sides, and one that says
//! `safe fn` has none. `plain fn` is a safe function without a contract, mostly
//! arithmetic outside `verus!`: `verification/contracts.py` finds that nothing which
//! it may call is unsafe, except instructions that use registers only.
//!
//! A ghost argument stands behind `;`. It has the size zero, so neither side passes
//! it, and a caller in C does not know it: what the entry asks for there is the
//! promise of that caller.
//!
//! `verification/contracts.py` refuses other declarations of these names, an entry
//! without `defined!`, and objects in which another symbol would be taken. What
//! stays trusted is that the linker takes that definition and that the caller's
//! `Dealloc` describes the same right as the allocator's private `Rest`.

#[macro_export]
macro_rules! linked {
    ($($name:ident)+) => { $($crate::$name! { declare })+ };
}
#[macro_export]
macro_rules! defined {
    ($($name:ident)+) => { $($crate::$name! { compare })+ };
}

/// The caller's side of an entry.
#[doc(hidden)]
#[macro_export]
macro_rules! declare {
    ($(#[$note:meta])* plain fn $name:ident($($p:ident: $t:ty),*) -> $u:ty) => {
        unsafe extern "C" {
            $(#[$note])*
            pub(crate) safe fn $name($($p: $t),*) -> $u;
        }
        ::vstd::prelude::verus! {
        pub assume_specification[ $name ]($($p: $t),*) -> $u;
        }
    };
    ($(#[$note:meta])* safe fn $name:ident($($p:ident: $t:ty),* $(; Tracked($g:ident): $gt:ty)?) -> ($r:ident: $u:ty) ensures { $($e:tt)* }) => {
        #[allow(improper_ctypes, invalid_runtime_symbol_definitions)] // The ghost argument.
        unsafe extern "C" {
            $(#[$note])*
            pub(crate) safe fn $name($($p: $t,)* $($g: $gt)?) -> $u;
        }
        ::vstd::prelude::verus! {
        pub assume_specification[ $name ]($($p: $t,)* $(Tracked($g): $gt)?) -> ($r: $u)
            ensures $($e)*;
        }
    };
    ($(#[$note:meta])* fn $name:ident($($p:ident: $t:ty),* $(; Tracked($g:ident): $gt:ty)?) -> ($r:ident: $u:ty)
        requires { $($q:tt)* } ensures { $($e:tt)* }) => {
        #[allow(improper_ctypes, invalid_runtime_symbol_definitions)] // The ghost argument.
        unsafe extern "C" {
            $(#[$note])*
            pub fn $name($($p: $t,)* $($g: $gt)?) -> $u;
        }
        ::vstd::prelude::verus! {
        pub assume_specification[ $name ]($($p: $t,)* $(Tracked($g): $gt)?) -> ($r: $u)
            requires $($q)*
            ensures $($e)*;
        }
    };
}

/// The side of the definition. Nothing calls the function that is made here, so it
/// is in no object.
#[doc(hidden)]
#[macro_export]
macro_rules! compare {
    ($(#[$note:meta])* plain fn $name:ident($($p:ident: $t:ty),*) -> $u:ty) => {
        const _: extern "C" fn($($t),*) -> $u = $name;
    };
    ($(#[$note:meta])* safe fn $name:ident($($p:ident: $t:ty),* $(; Tracked($g:ident): $gt:ty)?) -> ($r:ident: $u:ty) ensures { $($e:tt)* }) => {
        #[allow(improper_ctypes_definitions)]
        const _: extern "C" fn($($t,)* $($gt)?) -> $u = $name;
        #[allow(non_snake_case, dead_code, unused_imports)]
        mod $name {
            use super::*;
            ::vstd::prelude::verus! {
            fn as_agreed($($p: $t,)* $(Tracked($g): $gt)?) -> ($r: $u)
                ensures $($e)*
            {
                super::$name($($p,)* $(Tracked($g))?)
            }
            }
        }
    };
    ($(#[$note:meta])* fn $name:ident($($p:ident: $t:ty),* $(; Tracked($g:ident): $gt:ty)?) -> ($r:ident: $u:ty)
        requires { $($q:tt)* } ensures { $($e:tt)* }) => {
        #[allow(improper_ctypes_definitions)]
        const _: unsafe extern "C" fn($($t,)* $($gt)?) -> $u = $name;
        #[allow(non_snake_case, dead_code, unused_imports)]
        mod $name {
            use super::*;
            ::vstd::prelude::verus! {
            unsafe fn as_agreed($($p: $t,)* $(Tracked($g): $gt)?) -> ($r: $u)
                requires $($q)*
                ensures $($e)*
            {
                // SAFETY: the contract, which is the one of the entry.
                unsafe { super::$name($($p,)* $(Tracked($g))?) }
            }
            }
        }
    };
}

macro_rules! plain {
    ($($name:ident($($p:ident: $t:ty),*) -> $u:ty;)*) => { $(
        #[doc(hidden)]
        #[macro_export]
        macro_rules! $name {
            ($side:ident) => { $crate::$side! { plain fn $name($($p: $t),*) -> $u } };
        }
    )* };
}
plain! {
    exp(x: f64) -> f64;
    expf(x: f32) -> f32;
    expm1(x: f64) -> f64;
    expm1f(x: f32) -> f32;
    hypot(x: f64, y: f64) -> f64;
    sqrt(x: f64) -> f64;
}

#[doc(hidden)]
#[macro_export]
macro_rules! __errno_location {
    ($side:ident) => {
        $crate::$side! {
            /// Address of the calling thread's `errno` field, with no access permission.
            safe fn __errno_location() -> (at: *mut i32)
                ensures { errno_field(at) }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __velc_open_plain {
    ($side:ident) => {
        $crate::$side! {
            /// A descriptor, or -1 with `errno`. The mode counts for a new file only.
            fn __velc_open_plain(path: *const core::ffi::c_char, flags: i32, mode: u32) -> (fd: i32)
                requires { terminated(path) }
                ensures { true }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! malloc {
    ($side:ident) => { $crate::$side! {
        /// Null, or a new block with its bytes and the right to free it.
        safe fn malloc(size: usize; Tracked(given): Tracked<&mut Place>) -> (at: *mut u8)
            ensures { at@.addr != 0 ==> owns(final(given).own, at, size as int) && at@.addr % 16 == 0 }
    } };
}
#[doc(hidden)]
#[macro_export]
macro_rules! free {
    ($side:ident) => {
        $crate::$side! {
            /// Null, or a block that nobody can use any more, since all of its bytes
            /// come with it.
            fn free(at: *mut u8; Tracked(own): Tracked<Option<Own>>) -> (nothing: ())
                requires { at@.addr != 0 ==> own is Some && owns(own, at, own->0.size()) }
                ensures { true }
        }
    };
}
