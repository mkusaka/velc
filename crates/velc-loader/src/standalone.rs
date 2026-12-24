#![no_std]
//! Restricted two-image dynamic runtime. It may only be entered by the
//! kernel when named as PT_INTERP, never dlopen'ed into a foreign runtime.
mod binding;
mod bootstrap;
mod dynapi;
mod info;
mod layout;
mod mapping;
mod relocs;
mod tables;

use bootstrap::Plan;
use core::ffi::{c_char, c_int};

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
    fn _Exit(status: c_int) -> !;
}

// A single writer runs in the interpreter before any constructor. No
// process state is shared with the system's runtime or with other images.
static mut ACTIVE: Option<Plan> = None;
static mut PROGRAM_MAIN: usize = 0;

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_prepare_program(stack: usize, base: usize) -> usize {
    let Some(plan) = (unsafe { bootstrap::prepare(stack, base) }) else {
        return 0;
    };
    if plan.library.image.base != base || !unsafe { relocs::rebind(&plan.app, &plan.library) } {
        return 0;
    }
    unsafe {
        ACTIVE = Some(plan);
        dynapi::initialize(&plan);
    }
    let dep = plan.app.local_dependency;
    if dep != 0 {
        unsafe {
            __velc_early_thread(
                core::ptr::with_exposed_provenance_mut(stack),
                plan.app.image.base,
            )
        };
        if unsafe { dynapi::plugins::startup_chain(&plan.app.direct, plan.app.direct_count) }
            .is_none()
        {
            return 0;
        }
    } else if !unsafe { relocs::relocate(&plan.app, &plan.library, &[], None) } {
        return 0;
    }
    plan.app.image.entry
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_loader_start(
    main: Option<Main>,
    argc: c_int,
    argv: *mut *mut c_char,
) -> ! {
    let Some(main) = main else {
        unsafe { _Exit(127) }
    };
    // An application calls this startup ABI once, with its original argv.
    let Some(plan) = (unsafe { ACTIVE }) else {
        unsafe { _Exit(127) }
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
        unsafe { _Exit(127) }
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
unsafe extern "C" fn __velc_init_optional() {
    let Some(p) = (unsafe { ACTIVE }) else {
        unsafe { _Exit(127) }
    };
    unsafe {
        dynapi::plugins::startup_constructors();
    }
    if !unsafe { bootstrap::hooks(p.app.image.text, p.app.initial, p.app.init_fn, false) } {
        unsafe { _Exit(127) }
    }
    unsafe {
        dynapi::plugins::mark_app();
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_fini_optional() {
    let mark = unsafe { dynapi::plugins::fini_mark() };
    unsafe {
        dynapi::plugins::shutdown(mark);
    }
    let Some(p) = (unsafe { ACTIVE }) else {
        unsafe { _Exit(127) }
    };
    if !unsafe { bootstrap::hooks(p.app.image.text, p.app.finalizers, p.app.fini_fn, true) } {
        unsafe { _Exit(127) }
    }
    if mark != 0 {
        unsafe {
            dynapi::plugins::shutdown(0);
        }
    }
}


#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
