# Native Linux x86-64 SDK subset

Use `tools/velc-cc app.c -o app` after `make build`. It is a thin compiler
driver for unprivileged Linux x86-64 LP64 programs. It defaults to
ET_EXEC. Add `-static-pie` when compiling **and** linking to select
the bounded self-relocating GNU ld profile (no interpreter). A separate
`--velc-dynamic` profile selects the local interpreter with
initial-exec TLS, PIC objects and eager binding. Use `-shared` or
`--velc-shared` for a trusted local [module](../../crates/velc-loader/README.md). Never install or substitute
this interpreter globally. The driver
uses **only** these headers, the verified-build startup object, and the
archive by default. It ignores global compiler include-path variables.
It deliberately supplies no C++ standard library, GCC builtins library,
libm, other compiler runtime, general-purpose shared loader, or thread creation. Unsupported
functions produce a compile or link error. Do not install this subset in
system include directories. Some headers contain just the types required by
an implemented API.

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
