# Native Linux x86-64 SDK subset

Use `tools/velc-cc app.c -o app` after `make build`. It is a thin compiler
driver for unprivileged Linux x86-64 LP64 programs. It defaults to
ET_EXEC. Add `-static-pie` when compiling **and** linking to select
the bounded self-relocating GNU ld profile (no interpreter).
`--velc-dynamic` selects the local [interpreter](../../crates/velc-ldso/README.md),
PIC objects and eager binding. Use `-shared` or `--velc-shared` for a module. Never install or substitute
this interpreter globally. The driver
uses **only** these headers, the verified-build startup object, and the
archive by default. It ignores global compiler include-path variables.
It deliberately supplies no C++ standard library, GCC builtins library,
libm, other compiler runtime, or thread creation. Unsupported
functions produce a link error. Do not install this subset in
system include directories.

`make sdk` compiles every public header individually, twice per translation
unit, as C11 and C++17 with GNU feature declarations. No host include paths
are used. It then checks:

- C declaration compatibility, by looking up every advertised SDK name in
  pinned musl 1.2.6 and redeclaring it with the candidate's own signatures.
  Non-header implementation names are separately listed in the report.
- Sizes, alignment, offsets, scalar type classes, numeric constants, format
  strings and selected initializers through **two independently compiled**
  object sections. No reference code or headers enter candidate builds.
- The original 109-record reference layout probe is also compiled with
  just the project's headers and executed three times: ET_EXEC, static PIE
  and two-image dynamic PIE. Each result must match the pinned TSV exactly.
  Matching opaque pthread storage does not imply thread creation or general
  synchronization support.
- An incompatible declaration and a shifted field record as failure controls.
- A working example and a split compile/link, including heap records,
  directory APIs, IPv6 text and reader/writer locks. Header dependency lists,
  static ELF linkage, map ownership and stdout are checked. A poisoned host
  include path and unqualified `-pie` request are negative controls.

See `evidence/sdk.json` for individual records. This is not a proof of ABI
equivalence, feature-test namespace behavior in every mode, all transitive
includes, unsupported APIs, or C++ overload compatibility. The C locale is
the supported character-classification profile. The syscall and termios-like
constants cover only selected Linux interfaces. The SDK supplies a native
LP64 fenv, wide conversion state and selected process-wait types.
Opaque state has matching storage, not cross-libc state serialization. Network tests use local
socket pairs and IPv4/IPv6 loopback only; no public address is contacted.

## Generated headers

The headers in `include/` and `aarch64/include/` declare the complete public
interface of musl 1.2.6 in every feature mode, including functions that velc
does not implement. Those still fail at link time. Except for `features.h`,
`stdc-predef.h` and `bits/types.h`, they are written by
`abi/tools/gen_headers.py`; change the generator, not its output. It needs
clang and one installed musl include directory per architecture:

    for a in x86_64 aarch64; do mkdir -p $WORK/$a && (cd $WORK/$a &&
        make -f $MUSL_SRC/Makefile srcdir=$MUSL_SRC ARCH=$a prefix=$WORK/musl-$a install-headers); done
    abi/tools/gen_headers.py --x86 $WORK/musl-x86_64/include --arm $WORK/musl-aarch64/include --check

Without `--check` it updates the headers. `tests/aarch64/abi/headers.py`
compares the result with musl independently of the generator: natively with GCC
on AArch64, or with clang through `--target x86_64-linux-musl`. As in musl,
`sys/kd.h`, `sys/vt.h` and `sys/soundcard.h` need Linux kernel headers, and
`aio.h` needs a POSIX feature macro in strict ISO C modes.

velc has no `stdatomic.h`, as musl: `velc-cc` finds the one of the compiler. GCC's
can ask libatomic for `atomic_is_lock_free`, which velc and musl do not have, so a
program that calls it may not link.
