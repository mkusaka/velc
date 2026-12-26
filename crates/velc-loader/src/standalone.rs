#![no_std]
//! Restricted two-image dynamic runtime. It may only be entered by the
//! kernel when named as PT_INTERP, never dlopen'ed into a foreign runtime.
mod binding;
mod bootstrap;
mod dynapi;
mod info;
mod layout;
mod mapping;
#[allow(dead_code)]
#[path = "../../velc-ldso/src/memory.rs"]
mod memory;
#[allow(dead_code)]
#[path = "../../velc-ldso/src/records.rs"]
mod records;
mod relocs;
#[allow(dead_code)]
#[path = "../../velc-ldso/src/shelf.rs"]
mod shelf;
mod space;
mod state;
mod tables;

use bootstrap::Plan;
use core::ffi::{c_char, c_int};
use dynapi::plugins;
use plugins::registry;
use state::give_up_process;
use vstd::prelude::*;

core::arch::global_asm!(
    ".hidden __velc_init_optional",
    ".hidden __velc_fini_optional",
    ".hidden __velc_loader_start",
    ".hidden __velc_prepare_program",
    ".hidden __velc_start_loaded"
);

type Main = unsafe extern "C" fn(c_int, *mut *mut c_char, *mut *mut c_char) -> c_int;
unsafe extern "C" {
    fn __velc_early_thread(stack: *mut usize, bias: usize);
    fn __velc_start_loaded(stack: *mut usize, bias: usize, main: Main) -> !;
}

// A single writer runs in the interpreter before any constructor. No
// process state is shared with the system's runtime or with other images.
static mut ACTIVE: Option<Plan> = None;
static mut PROGRAM_MAIN: usize = 0;

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_prepare_program(stack: usize, base: usize) -> usize {
    // SAFETY: the entry of the interpreter calls this once, with the stack of
    // the kernel and the address where the kernel mapped it.
    unsafe { begin(core::ptr::with_exposed_provenance(stack), base) }
}

verus! {
/// Set up the first thread, before any image can have thread-local data.
#[verifier::external_body]
fn early_thread(stack: *const usize, bias: usize)
    requires stack@.addr > 0,
{
    // SAFETY: the stack of the kernel; its vector names the program at `bias`.
    unsafe { __velc_early_thread(stack.cast_mut(), bias) }
}

/// Check, relocate and publish everything that the program needs. The address
/// of its entry, or zero.
///
/// # Safety
/// As for `bootstrap::prepare`, and nothing else ran in this process.
unsafe fn begin(stack: *const usize, base: usize) -> usize {
    let Some(plan) = (unsafe { bootstrap::prepare(stack, base) }) else { return 0; };
    if !relocs::rebind(&plan.app, &plan.library) { return 0; }
    registry::activate(plan);
    dynapi::initialize(&plan);
    if plan.app.local_dependency != 0 {
        early_thread(stack, plan.app.image.base);
        if plugins::startup_chain(&plan.app).is_none() { return 0; }
    } else if !relocs::relocate(&plan.app, &plan.library, &[], None) {
        return 0;
    }
    plan.app.image.entry
}

/// The constructors of the program, after those of the images it needs.
fn construct() {
    let Some(p) = registry::active() else { give_up_process() };
    plugins::startup_constructors();
    if !bootstrap::hooks(p.app.image.text, p.app.initial, p.app.init_fn, false) { give_up_process() }
    registry::mark_app();
}

/// The destructors: of images that came after the program, of the program, and
/// of the images that it needs.
fn destroy() {
    let mark = registry::fini_mark();
    plugins::shutdown(mark);
    let Some(p) = registry::active() else { give_up_process() };
    if !bootstrap::hooks(p.app.image.text, p.app.finalizers, p.app.fini_fn, true) { give_up_process() }
    if mark != 0 { plugins::shutdown(0); }
}
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_loader_start(
    main: Option<Main>,
    argc: c_int,
    argv: *mut *mut c_char,
) -> ! {
    let Some(main) = main else { give_up_process() };
    // An application calls this startup ABI once, with its original argv.
    let Some(plan) = registry::active() else {
        give_up_process()
    };
    if (unsafe { PROGRAM_MAIN }) != 0
        || !bootstrap::entry(
            plan.stack,
            plan.argc,
            plan.app.image.text,
            main as usize,
            argc,
            argv.addr(),
        )
    {
        give_up_process()
    }
    unsafe {
        PROGRAM_MAIN = main as usize;
        __velc_start_loaded(
            core::ptr::with_exposed_provenance_mut(plan.stack),
            plan.app.image.base,
            main,
        )
    }
}

#[unsafe(no_mangle)]
extern "C" fn __velc_init_optional() {
    construct();
}

#[unsafe(no_mangle)]
extern "C" fn __velc_fini_optional() {
    destroy();
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
