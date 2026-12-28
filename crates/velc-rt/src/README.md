# velc Linux x86-64 static runtime slice

This is a native SysV x86-64 runtime. The commands below cover
the ordinary ET_EXEC profile. The project also provides a
[restricted static PIE path](../../velc-boot/README.md). It is not a
general musl replacement or a dynamic loader. Each real executable tested
below has no INTERP, DYNAMIC, DT_NEEDED, or undefined ELF symbols.

## Integrate

1. Copy `lib.rs`, `auxv.rs`, `startup_checks.rs`, `exit_plan.rs`, `standalone.rs`, and `../../velc-boot/src/crt1.S` together. Compile
   the wrapper to a distinct object with pinned Rust:

   ```
   opts=(--crate-name velc_runtime --crate-type lib --edition 2024
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc
     --emit obj -D warnings)
   verus --output-json --compile "${opts[@]}" -o runtime.o standalone.rs > runtime-verification.json
   python3 verification_check.py runtime-verification.json
   vdir="$(dirname "$(realpath "$(command -v verus)")")"
   rustc "${opts[@]}" --extern "vstd=$vdir/libvstd.rlib" -L "dependency=$vdir" \
     -o runtime-rustc.o standalone.rs
   cmp runtime.o runtime-rustc.o
   cc -c -o crt1.o crt1.S
   ```

2. Add runtime.o to **the native archive** and provide crt1.o as a
   separate startup artifact. Link `ld -static -z noexecstack -o app crt1.o
   app.o libvelc.a`, using the native GNU ELF linker script or an equivalent
   script with init/fini array boundary symbols. Do not set a dynamic
   interpreter or link a foreign libc in this mode. In particular, do not
   load the runtime in a hosted DSO or use these wrappers from a hosted Rust test
   process: its FS layout is private to velc. Link with ordinary C object
   flags `-fno-pie`; TLS must resolve to the initial local-exec TLS image.

3. `MUSL_CC=/path/to/musl-1.2.6/bin/musl-gcc ./check.sh` builds with
   Rust 1.100.1, GNU `cc`, `c++`, binutils, and installed Clippy. It compiles
   the same C and C++ objects once and compares behavior in two static ELF
   executables per input. The musl side assumes a demonstrably pinned install
   prefix; it never selects a fallback.

## Supported and actually checked

- Kernel-stack argc, argv, envp; weak C aliases environ and _environ
  bound to global __environ. getauxval is weak, bound to __getauxval.
- Initial thread pointer; initialized and zero-filled local-exec C TLS,
  including 128/256-byte alignment; default x86-64 stack-protector guard.
- _init/_fini hooks and ordered init/fini arrays; normal C atexit and
  C++ __cxa_atexit, _Exit and _exit. Registration is single-thread
  only, in-runtime callbacks have LIFO order, and the stack expands by
  mmap beyond 32 entries. __cxa_finalize is intentionally a no-op as
  in the reference. Exit does not flush streams; the present stdio implementation is unbuffered.
- Raw Linux read/write/pread/pwrite/close/lseek, open/openat, unlink/unlinkat,
  pipe/pipe2, process identifiers, dup/dup2, fsync. Error conversion sets
  errno only on failure; success preserves it. The C test compares normal
  and failing operations, normal exit status, callback order, and file I/O.
  Not every exported wrapper/branch is exercised. No cancellation points:
  the stream implements one process thread only and no async I/O library.
- Rust runtime object passes rustfmt and Clippy `-D warnings`. The test
  executables do not link even the parent project's memory primitives, so
  this validates that no generated libc dependency leaked into startup.
  C++ test is freestanding, without exceptions, RTTI, or STL.

## Proofs and proof boundary

`startup_checks.rs` is live code called by the compiled runtime. Verus
checks these pure functions and their proof obligations with no
local trusted bodies:

- Linux syscall error-window conversion and exact positive errno.
- Integer argc-to-environment slot offset; ELF64 program-header table
  geometry and native pointer-size/address range limits.
- Auxv tag classification and exact state transitions, retaining all other
  fields; program-header disposition (ignore, reject loader/dynamic,
  or handle nonempty TLS).
- TLS segment acceptance, padding and link-address congruence, exact
  bounded offset, startup mmap envelope, TLS source/destination address
  range arithmetic, TCB alignment and independent canary/errno field
  containment, and the exact x86-64 stack-guard bit mask.

The exact runtime also uses `exit_plan.rs` for atexit phase, block, and slot
transitions. Machine checks cover Collecting → Draining → Drained,
permitted registration during Draining, rejection after Drained,
recursive exit rejection, old-block drop only when empty, reserve a new
block only when full, and the size/index bounds of each read and write
within its native block. The block sequence lemmas show why the adjacent
logical initialized prefixes give LIFO, and why committing a pop before
a callback puts a newly registered handler ahead of older remaining
handlers. The actual Rust runtime commits the count before invoking C.
The raw mmap/list pointer changes, cell reads/writes and C callbacks are
not proved by those lemmas; they are the correspondence boundary to this
model. Registry calls require the one velc-owned process thread. Signal
handler mutation, longjmp out of a callback, cross-thread registration,
and foreign runtime access are unsupported.

The static differential starts with 70 registered callbacks and adds 40
inside its newest callback, checking exact order across several blocks,
no-op __cxa_finalize, and refusal to register after drain. It runs _Exit
without executing handlers, and checks both runtimes terminate recursively
invoked exit with SIGSEGV. Verus also rejects a deliberately incorrect
pop-index source mutation; the mutated runtime is not shipped.

The production startup object is emitted by Verus and checked byte-for-byte
against ordinary rustc with the same inputs and codegen flags. The proof
gate requires the pinned verifier, complete verification, all required
functions, and no locally assumed/external proof bodies. The actual static
ELF built with this object refuses injected bad phent, phnum overflow,
misaligned phdr, and secure startup before main. The tests are not formal
proofs of the whole CRT or libc behavior.

The kernel, SysV x86-64 ABI, ELF linker layout/section bounds, Rust/LLVM
lowering and entry/syscall assembly are trusted. Verus proves numeric
bounds, not that kernel-provided pointers refer to readable mapped
regions. Reading argv/envp/auxv terminators, loading PHDRs or entropy,
mmap placement and zero-fill semantics, volatile TLS-byte movement,
setting FS, actual errno stores, callbacks, and raw syscall correctness
are outside the proof. The raw assembly/unsafe Rust before FS are audited
and tested, not machine-code-proven. `AT_SECURE`, foreign-ELF
startup, dynamic TLS, pthreads and cancellation are unsupported.
The allocator and stdio streams are separate members. AT_SECURE is
refused. A static entry still rejects a foreign interpreter. The
[dynamic linker](../../velc-ldso/README.md) uses `loaded.rs`, which
gives it a thread record before it loads anything.

Reference used: musl v1.2.6, commit
`9fa28ece75d8a2191de7c5bb53bed224c5947417`.

Initial Linux stack extension: the executable envp scan computes the first
terminator-inclusive count and the auxv fold computes last PHDR/PHENT/PHNUM
and RANDOM values. Privilege is sticky across duplicate tags. A linker-wrapped
test injects nonzero AT_SECURE followed by zero and checks rejection; two zero
entries reach main. The getauxval path checks first match, absence and preserving
errno for zero-valued hits. Kernel-provided finite views, live addresses,
TLS errno stores, actual syscall results and FS remain outside the theorem.

Additional startup gates reject mismatched real/effective kernel credentials
and counts exceeding the native 16-bit image descriptor. A real static
program tests first-match, empty, invalid and absent getenv keys under
replacement of environ; multiple linked variants exercise the program-header
callback with and without the thread-local image. For a static executable,
dladdr reports no dynamic symbol and leaves the info slot untouched. This
is separate from the dynamic profile's strong dladdr implementation.
