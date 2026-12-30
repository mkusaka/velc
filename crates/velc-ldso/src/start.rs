//! Startup stages, from the kernel's entry to the program's.
use super::files::__velc_open_plain;
use super::mapping::NOWHERE;
use super::object::*;
use super::records::{Arguments, assign, auxiliary, size};
use super::shelf::Shelf;
use super::state::*;
use super::{api, load, machine, reloc, relr, run};
use core::ffi::{CStr, c_char, c_int};
use core::{ptr, slice};

#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(include_str!("start_aarch64.S"));
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("start_x86_64.S"));
core::arch::global_asm!(
    ".hidden __velc_ld_begin, __velc_ld_static, __velc_ld_main, __velc_ld_module",
    ".hidden __velc_open_plain, __velc_close_plain, __velc_read_plain",
    ".hidden __velc_loader_start",
    // The interpreter is present for every shared program, even before its first dlopen.
    ".pushsection .text.__velc_tls_images,\"ax\",@progbits",
    ".globl __velc_tls_images",
    ".hidden __velc_tls_images, __velc_ld_images",
    ".type __velc_tls_images,@function",
    "__velc_tls_images:",
    #[cfg(target_arch = "x86_64")]
    "jmp __velc_ld_images",
    #[cfg(target_arch = "aarch64")]
    "b __velc_ld_images",
    ".size __velc_tls_images,.-__velc_tls_images",
    ".popsection",
    // Every shared program needs the startup TLS table, also for later threads.
    ".pushsection .text.__velc_startup_images,\"ax\",@progbits",
    ".globl __velc_startup_images",
    ".hidden __velc_startup_images, __velc_ld_startup_images",
    ".type __velc_startup_images,@function",
    "__velc_startup_images:",
    #[cfg(target_arch = "x86_64")]
    "jmp __velc_ld_startup_images",
    #[cfg(target_arch = "aarch64")]
    "b __velc_ld_startup_images",
    ".size __velc_startup_images,.-__velc_startup_images",
    ".popsection",
);

type Main = unsafe extern "C" fn(c_int, *mut *mut c_char, *mut *mut c_char) -> c_int;
#[repr(C)]
#[derive(Clone, Copy)]
struct Module {
    source: usize,
    files: usize,
    memory: usize,
    offset: usize,
}
unsafe extern "C" {
    fn __velc_ld_begin(argv: *mut *mut c_char, envp: *mut *mut c_char, auxv: *const usize);
    fn __velc_ld_static(table: *const Module, count: usize, span: usize, align: usize) -> bool;
    fn __velc_ld_secure();
    fn __velc_ld_main(main: Main, argc: c_int, argv: *mut *mut c_char, base: usize) -> !;
    fn __velc_close_plain(fd: c_int) -> c_int;
    fn _exit(status: c_int) -> !;
    fn getenv(name: *const c_char) -> *mut c_char;
    fn strerror(error: c_int) -> *const c_char;
}

mod at {
    pub(super) const PHDR: usize = 3;
    pub(super) const PHENT: usize = 4;
    pub(super) const PHNUM: usize = 5;
    pub(super) const PAGESZ: usize = 6;
    pub(super) const ENTRY: usize = 9;
    pub(super) const UID: usize = 11;
    pub(super) const EUID: usize = 12;
    pub(super) const GID: usize = 13;
    pub(super) const EGID: usize = 14;
    pub(super) const SECURE: usize = 23;
    pub(super) const EXECFN: usize = 31;
    pub(super) const SYSINFO_EHDR: usize = 33;
}

/// Stage 1. Nothing here may need a relocated address.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_relative(base: usize, dynv: *const usize) {
    unsafe {
        let (mut table, mut size) = (0, 0);
        let mut tags = Pairs::new(dynv);
        while let Some((key, value)) = tags.next() {
            match key {
                dt::RELA => table = value,
                dt::RELASZ => size = value,
                _ => {}
            }
        }
        let table = ptr::with_exposed_provenance(base.wrapping_add(table));
        relr::relative(base, table, size);
    }
}

/// Stage 2. Bind the interpreter to itself, so that it can call the C
/// library; the program's definitions may replace some bindings later.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_symbols(stack: *mut usize, base: usize, dynv: *mut usize) {
    unsafe {
        let d = &mut *libc();
        let e = ptr::with_exposed_provenance::<Ehdr>(base).read();
        d.base = base;
        d.dynv = dynv;
        d.name = c"libc.so".as_ptr();
        d.shortname = d.name;
        d.phdr = d.at(e.phoff);
        d.phnum = e.phnum as usize;
        d.phentsize = e.phentsize as usize;
        d.decode();
        STATE.head = libc();
        STATE.tail = libc();
        STATE.syms_tail = libc();
        let _ = reloc::one(libc());
        if let Some(page) = search(auxiliary(stack), at::PAGESZ) {
            STATE.page = page;
        }
    }
}

#[repr(C)]
struct Jump {
    entry: usize,
    stack: *mut usize,
}

/// Stage 3. The C library works; prepare the program.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_ld_run(stack: *mut usize) -> Jump {
    unsafe {
        let auxv = auxiliary(stack);
        let argv = stack.add(1).cast::<*mut c_char>();
        __velc_ld_begin(argv, argv.add(stack.read() + 1), auxv);
        load::kernel_mapped(libc());
        if !machine::record(&mut *libc()) {
            _exit(127);
        }
        let aux = Tags::<34>::read(Pairs::new(auxv));
        STATE.secure = !(at::UID..=at::EGID).all(|k| aux.has(k))
            || aux.get(at::UID) != aux.get(at::EUID)
            || aux.get(at::GID) != aux.get(at::EGID)
            || aux.get(at::SECURE) != 0;
        let mut preload = ptr::null();
        if !STATE.secure {
            STATE.env_path = getenv(c"LD_LIBRARY_PATH".as_ptr());
            preload = getenv(c"LD_PRELOAD".as_ptr()).cast_const();
        }
        let app = &raw mut APP;
        let mut start = stack;
        let mut argv0 = ptr::null_mut();
        let entry = if aux.get(at::PHDR) != LIBC.phdr.addr() {
            program(&mut *app, &aux, argv);
            aux.get(at::ENTRY)
        } else {
            command(&mut *app, &mut start, &mut preload, &mut argv0)
        };
        // A library that is listed has no entry point and is not entered.
        if !STATE.listing && !machine::enters(app, entry) {
            refuse(&*app);
        }
        // The program is named, also when the interpreter was executed.
        let program = start.add(1).cast::<*const c_char>().read();
        if !load::place_program_tls(&mut *app) {
            no_tls(program, (*app).tls.size);
        }
        (*app).decode();
        STATE.head = app;
        STATE.tail = app;
        STATE.syms_tail = app;
        // One empty list each for the interpreter and the kernel's object.
        static mut NONE: [*mut Dso; 2] = [ptr::null_mut(); 2];
        let none = &raw mut NONE;
        let [first, second] = &mut *none;
        LIBC.deps = Shelf::over(slice::from_mut(first));
        // The interpreter's own first binding never counts as relocated.
        LIBC.relocated = false;
        if !preload.is_null() {
            load::preload(preload);
        }
        let _ = load::dependencies(app);
        for p in Chain(app) {
            api::add_symbols(p);
        }
        if aux.get(at::SYSINFO_EHDR) != 0 {
            kernel_object(
                aux.get(at::SYSINFO_EHDR),
                Shelf::over(slice::from_mut(second)),
            );
        }
        // musl dies if the section is read-only.
        let dynv = (*app).dynv;
        if machine::writable(app, dynv.addr(), size(Pairs::new(dynv))) {
            assign(dynv, dt::DEBUG, (&raw mut DEBUG).expose_provenance());
        }
        STATE.main_queue = run::queue(app).unwrap_or(Shelf::none());
        // The program comes last: its copy relocations read data that the
        // relocations of the libraries initialize.
        let _ = reloc::all((*app).next);
        let _ = reloc::all(app);
        static_tls(program);
        if STATE.failed {
            _exit(127);
        }
        if STATE.listing {
            _exit(0);
        }
        STATE.tls_startup = STATE.tls_count;
        STATE.entry = entry;
        api::register();
        STATE.runtime = true;
        publish_debug();
        if !argv0.is_null() {
            start.add(1).cast::<*mut c_char>().write(argv0);
        }
        if STATE.secure {
            __velc_ld_secure();
        }
        set_errno(0);
        Jump {
            entry,
            stack: start,
        }
    }
}

/// Describe the program that the kernel mapped next to the interpreter.
unsafe fn program(app: &mut Dso, aux: &Tags<34>, argv: *mut *mut c_char) {
    unsafe {
        app.phdr = ptr::with_exposed_provenance(aux.get(at::PHDR));
        app.phnum = aux.get(at::PHNUM);
        app.phentsize = aux.get(at::PHENT);
        let (mut interpreter, mut tls) = (0, 0);
        let mut headers = Dso::headers(app);
        while let Some(p) = headers.next() {
            match p.kind {
                PT_PHDR => app.base = aux.get(at::PHDR).wrapping_sub(p.vaddr),
                PT_INTERP => interpreter = p.vaddr,
                PT_TLS => {
                    tls = p.vaddr;
                    app.tls.files = p.filesz;
                    app.tls.size = p.memsz;
                    app.tls.align = p.align;
                }
                _ => {}
            }
        }
        if app.tls.size != 0 {
            app.tls.image = app.base.wrapping_add(tls);
        }
        if interpreter != 0 {
            LIBC.name = app.at(interpreter);
        }
        let run = ptr::with_exposed_provenance::<c_char>(aux.get(at::EXECFN));
        app.name = if aux.has(at::EXECFN) && !CStr::from_ptr(run).to_bytes().starts_with(b"/proc/")
        {
            run
        } else {
            argv.read()
        };
        load::kernel_mapped(app);
        let path = if interpreter == 0 {
            0
        } else {
            app.base.wrapping_add(interpreter)
        };
        if !machine::program(app, path) {
            refuse(app);
        }
    }
}

unsafe fn refuse(app: &Dso) -> ! {
    unsafe {
        dprintf(2, c"%s: Not a valid dynamic program\n".as_ptr(), app.name);
        _exit(127);
    }
}

unsafe fn usage(name: *const c_char) -> ! {
    unsafe {
        dprintf(
            2,
            machine::USAGE.as_ptr(),
            c"1.2.6".as_ptr(),
            name,
            if STATE.listing {
                c"".as_ptr()
            } else {
                c" [args]".as_ptr()
            },
        );
        _exit(1)
    }
}

/// The interpreter was executed itself, to list or to run a program.
unsafe fn command(
    app: &mut Dso,
    start: &mut *mut usize,
    preload: &mut *const c_char,
    argv0: &mut *mut c_char,
) -> usize {
    unsafe {
        // SAFETY: the stack of the kernel; the loop below only reads it through this.
        let arguments = Arguments::new(*start);
        let argument = |i: usize| ptr::with_exposed_provenance_mut::<c_char>(arguments.argument(i));
        let own = argument(0);
        let mut at = 1;
        if own.is_null() {
            usage(c"".as_ptr());
        }
        if CStr::from_ptr(own).to_bytes().ends_with(b"ldd") {
            STATE.listing = true;
        }
        loop {
            let word = argument(at);
            if word.is_null() {
                usage(own);
            }
            let Some(option) = CStr::from_ptr(word).to_bytes().strip_prefix(b"--") else {
                break;
            };
            at += 1;
            if option.is_empty() {
                break;
            }
            if option == b"list" {
                STATE.listing = true;
                continue;
            }
            // "--name value" and "--name=value" are both accepted.
            let mut value = |name: &[u8]| -> Option<*mut c_char> {
                let rest = option.strip_prefix(name)?;
                match rest.first() {
                    Some(b'=') => Some(word.add(name.len() + 3)),
                    Some(_) => usage(own),
                    None if argument(at).is_null() => usage(own),
                    None => {
                        at += 1;
                        Some(argument(at - 1))
                    }
                }
            };
            if let Some(v) = value(b"library-path") {
                STATE.env_path = v;
            } else if let Some(v) = value(b"preload") {
                *preload = v;
            } else if let Some(v) = value(b"argv0") {
                *argv0 = v;
            } else {
                usage(own);
            }
        }
        let path = argument(at);
        if path.is_null() {
            usage(own);
        }
        // The program sees a stack that begins with its own arguments.
        *start = arguments.skip(at);
        let fd = __velc_open_plain(path, 0, 0);
        if fd < 0 {
            let why = strerror(errno());
            dprintf(2, c"%s: cannot load %s: %s\n".as_ptr(), own, path, why);
            _exit(1);
        }
        // Only a list needs the path of the interpreter.
        let mapped = load::map(fd, app)
            .filter(|(_, path)| !STATE.listing || app.phnum == 0 || *path != NOWHERE);
        let Some((entry, interpreter)) = mapped else {
            dprintf(
                2,
                c"%s: %s: Not a valid dynamic program\n".as_ptr(),
                own,
                path,
            );
            _exit(1);
        };
        __velc_close_plain(fd);
        LIBC.name = own;
        app.name = path;
        if STATE.listing {
            if app.phnum != 0 && interpreter != 0 {
                LIBC.name = ptr::with_exposed_provenance(interpreter);
            }
            dprintf(1, c"\t%s (%p)\n".as_ptr(), LIBC.name, LIBC.base);
        }
        entry
    }
}

/// The vDSO is listed and can be searched by handle, but never globally.
unsafe fn kernel_object(base: usize, no_deps: Shelf<*mut Dso>) {
    unsafe {
        let d = &raw mut VDSO;
        let d = &mut *d;
        let e = ptr::with_exposed_provenance::<Ehdr>(base).read();
        d.phdr = ptr::with_exposed_provenance(base.wrapping_add(e.phoff));
        d.phnum = e.phnum as usize;
        d.phentsize = e.phentsize as usize;
        let mut headers = Dso::headers(d);
        while let Some(p) = headers.next() {
            match p.kind {
                PT_DYNAMIC => {
                    d.dynv = ptr::with_exposed_provenance_mut(base.wrapping_add(p.offset))
                }
                PT_LOAD => d.base = base.wrapping_sub(p.vaddr).wrapping_add(p.offset),
                _ => {}
            }
        }
        if d.dynv.is_null() {
            return;
        }
        if !machine::record(d) {
            return;
        }
        d.name = c"".as_ptr();
        d.shortname = c"linux-gate.so.1".as_ptr();
        d.relocated = true;
        d.deps = no_deps;
        d.decode();
        load::append(&raw mut VDSO);
    }
}

/// Lay out the TLS of every startup module in the final thread record.
unsafe fn static_tls(program: *const c_char) {
    unsafe {
        let count = STATE.tls_count;
        if count == 0 {
            return;
        }
        let mut table = Shelf::<Module>::fresh(count);
        if table.made() {
            for p in Chain(STATE.head).filter(|p| (**p).tls_id != 0) {
                let t = (*p).tls;
                let module = Module {
                    source: t.image,
                    files: t.files,
                    memory: t.size,
                    offset: t.offset,
                };
                table.set((*p).tls_id - 1, module);
            }
            if __velc_ld_static(table.take(), count, STATE.tls_used, STATE.tls_align) {
                return;
            }
        }
        no_tls(program, STATE.tls_used);
    }
}
unsafe fn no_tls(program: *const c_char, size: usize) -> ! {
    unsafe {
        set_errno(12);
        dprintf(
            2,
            c"%s: Error getting %zu bytes thread-local storage: %m\n".as_ptr(),
            program,
            size,
        );
        _exit(127)
    }
}

/// The program's start code arrives here through `__libc_start_main`. This never
/// returns, but the empty function that a static program has in its place does, so
/// the caller sees a function without a result.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_loader_start(main: Option<Main>, argc: c_int, argv: *mut *mut c_char) {
    unsafe {
        match main {
            Some(main) => __velc_ld_main(main, argc, argv, APP.base),
            None => _exit(127),
        }
    }
}
