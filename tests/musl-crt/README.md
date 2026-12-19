# Conventional musl CRT startup (Linux x86-64)
The pinned musl v1.2.6 crt1 and Scrt1 already supply main, argc, argv,
and weak executable _init and _fini. The strong __libc_start_main
entry consumes those supplied values. It does not reconstruct a pointer
to the preceding argc stack word. The initialized executable follows
ordinary native velc constructor/exit order. The entry is internal
startup ABI, not a function callable after startup. Direct foreign
callers with arbitrary init/fini arguments are out of scope. Pinned
musl's own CRT always supplies these same executable hooks even
though its libc can resolve them instead of using the arguments.

An actual owned interpreter always uses its stronger hidden loader
dispatch with validated ACTIVE metadata, image bias, code windows
and matching original argv. It never falls back to the static path.
The DSO still has a single global default __libc_start_main and no
native dependency on a provider libc; native CRT hooks remain intact.
Do not use this entry to host velc inside another libc, for a standard
musl static PIE that needs musl's relocator, or to broaden the
interpreter's existing shared library/relocation handling.

One pinned C object runs under reference musl ET_EXEC and PIE,
pinned unmodified musl crt1 with velc, pinned unmodified musl Scrt1 with
the owned interpreter, and three velc-owned CRT profiles (ET_EXEC,
static PIE, interpreter PIE). It checks staged init/ctor/main/atexit/
dtor/fini order, argc/argv/environ/AUXV, initialization and distinction
of TLS on the initial and newly cloned worker threads, and exact exit
status. Link maps keep the CRT, app object, and libc provider exact.
The executable envp stride/overflow/alignment policy is checked by
Verus; a wrong-stride source mutation must fail before emitting an
object. SysV calling convention, Linux pointer provenance and actual
TLS/constructor effects are trusted boundaries.

## Original rcrt1 disposition (optional)
rcrt-gap.sh runs the same ordinary fixture as native ET_DYN without
PT_INTERP or DT_NEEDED, with the independently pinned, unmodified musl
v1.2.6 rcrt1.o in both links. The reference completes all startup
and termination stages; conventional static velc currently exits 127
before an application constructor. This diagnostic records a current
gap, not a permanently required refusal; keep it out of broad support
counts and revisit if a safe handoff is implemented.

The original x86-64 rcrt1 _start_c performs REL/RELA/RELR processing
before entering hidden __dls2 and the public libc entry. The base argument
to __dls2 is dropped and there is no pre-relocation libc hook. That
makes calling the current checked velc relocator or sealing RELRO
afterward insufficient: neither action can attest to or prevent the
original earlier writes. The conventional static entry intentionally
does not accept PT_DYNAMIC. The supported velc-owned rcrt1 continues
to prove writable windows for relative relocations before each write
and seals RELRO before entering the common runtime. The optional
reference trial proves only ordinary behavior of this owned fixture;
the fact that the incompatible candidate refuses after original CRT
work does not validate the old relocation path.

The archive and DSO also provide the genuine musl-style weak default
`_init` and `_fini` hooks. Their default behavior is to return without
running anything; constructors/destructors still use the ordinary runtime
and program sections. Strong program hooks or the original pinned
crti.o + .init/.fini fragments + crtn.o replace the weak defaults under a
normal linker. These are ELF entrypoints, not installed SDK declarations.
The fixture uses pinned foreign CRT objects only for compatibility tests;
velc itself is built without them.
