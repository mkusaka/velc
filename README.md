# velc

An independent, freestanding libc written in Rust, designed for formal
verification. **Not a drop-in libc or production release.** Linux x86-64 LP64
is the initial target. The compatibility oracle is musl v1.2.6; glibc is
a separate performance reference. No existing C or Rust libc is linked as
a runtime dependency. Do not replace your system libc or dynamic loader.

See [what has actually been compared](docs/compatibility-and-measurement.md) for release evidence, the allocator workload and the limits of the 115-applet count.

## Choosing a stdio policy

The default build preserves the native unlocked implementations. The narrower
`make getdelim-musl126` affects only the high-byte delimiter behavior.
`make stdio-musl126` selects that delimiter behavior **and** the nine ordinary
stdio functions to which musl's extension names are weak aliases. The three
policies retain true unlocked character I/O. Neither named option claims full
libc compatibility. Their archive and shared-library function addresses and
different compiled owners are checked when packaging an SDK.

### High-byte delimiters

The ordinary SDK keeps the existing POSIX unsigned-byte rule for `getdelim`.
To target the observed musl 1.2.6 behavior for delimiter values 128–255 on
x86-64, run `make getdelim-musl126` and select
`VELC_OUT="$PWD/target/getdelim-musl126"` when using `tools/velc-cc`.
The named build also covers the weak `__getdelim` alias; it does not claim
whole-libc compatibility. The stored proof and verified archive-member hashes
identify which stdio implementation an [SDK bundle](docs/SDK-BUNDLE.md) contains.
[The four input/cache configurations](tests/fgetln/byte-delimiter.md) explain why
the 384 known differences are not counted as musl matches in the default SDK.

A source bundle containing `CURRENT-CHECKPOINT.json` is explicitly a scoped
checkpoint. An independently reproduced release separately records the tested
source identity, both full invocation log hashes, and compared object and proof
inventories; older historical evidence in the tree is not evidence for a newer
revision. See [reproducing a full run](docs/reproduce-release.md).

## Build and check

Use a native Linux x86-64 glibc host with GCC/G++, GNU binutils, make,
Bash, Git, curl, unzip, tar and Python 3.11+. The toolchain is installed
locally to `.toolchain`. The reference prefix lives under `.refs`; neither
is installed into the host. Override with absolute `VELC_TOOLS` and
`VELC_REFS` directories when sharing prebuilt tools or the reference. Set
`VELC_VERIFY_JOBS=1` for a memory-constrained worker (default 3, range 1–4).

```sh
make bootstrap
make refs
# Optional early check for native allocator, startup TLS and TCB regressions:
make quick-check
# Full verifier, differential, ABI and multi-ISA gates:
make check
# Optional upstream application suite (fetches a separate source tree):
make applications
make bench CACHE=hot SAMPLES=7
make bench CACHE=rotate SAMPLES=7
./benches/sort.sh  # optional: matched callbacks and sorting profiles
# Optional reference source (glibc is not a build dependency):
make glibc
# This stricter check is intentionally red while public names are missing:
make full-abi
```

`make build` creates three distinct outputs under `target/velc/`:

- `libvelc.a`: the native archive for static ET_EXEC and static PIE.
- `libvelc.so`: the leaf-only DSO for comparison inside a foreign process.
- `libc.so`: an [owned ELF interpreter and libc](crates/velc-loader/README.md)
  for one supported, dynamically linked PIE. Never dlopen it into a host process
  or install it in a system directory.

Verus compiles the [reviewed no_std modules](verification/components.py); a second rustc compile with the
proof syntax erased must produce the same bytes for each. The hosted comparison
DSO is a library of implemented primitives, **not** a dynamic loader.
Pure Cargo builds are for lints and tests, not for shipping the library;
run `source tools/env.sh` before a manual Cargo command.

The symbol baseline counts 1,666 public static names and 1,650 shared names.
The dynamic comparison now uses the **owned interpreter**. The smaller
hosted DSO has a separate symbol list and a separate gate; earlier checkpoints
reported this hosted surface alone. See `abi/musl/{static,dynamic,hosted}.txt`.
Each audit compares metadata and missing names with the freshly built
reference. `make check` fails on a regression of that subset; it is **not**
the full-ABI gate. Consult `target/velc/latest-audit` for the exact gap file.
Neither list equality nor a green differential test constitutes proof of ABI
or full observable equivalence.

The initial proof scope is control flow over a byte-addressed memory model,
under explicit trusted machine operations and caller preconditions.
`verification/check.py` checks verifier identity, scope, result and reviewed
trust annotations. It does not verify external assembly, C preconditions,
Rust lowering, the linker, or the kernel. Performance is assessed per case:
see [benchmark methodology](benches/README.md) and
[ABI scope](abi/tools/ABI_SCOPE.md).

License undecided. See [third-party data notices](THIRD_PARTY_NOTICES.md). No publication or registry reservation is implied.


## Running a static executable

After `make check`, this demonstrates a complete link without a host CRT,
using only the **velc SDK headers, startup object and static archive**:

```sh
source tools/env.sh
mkdir -p target/example
printf '%s\n' '#include <stdio.h>' 'int main(void) { return puts("velc") < 0; }' >target/example/hello.c
tools/velc-cc -O2 -Wall -Wextra target/example/hello.c -o target/example/hello
target/example/hello
nm -u target/example/hello   # empty
tools/velc-cc -static-pie -O2 target/example/hello.c -o target/example/hello-pie
target/example/hello-pie
readelf -lWd target/example/hello-pie  # DYN, no interpreter or dependency
```

The current runtime is unprivileged, with a tested subset of native pthread and C11 threads. It supports
ordinary static ET_EXEC and a [restricted self-relocating static
PIE](crates/velc-pie/README.md) using this project's GNU ld layout.
The latter is neither an ELF interpreter nor a general loader. See [startup and TLS](crates/velc-rt/src/README.md),
[allocation](crates/velc-alloc/README.md),
[integer parsing](crates/velc-intparse/README.md), and
[streams and opt-in buffering](crates/velc-stdio/README.md) for the supported subset.
The comparison DSO does not own FS, standard streams, an allocator or
process startup. Locale-sensitive byte operations currently follow only the
tested bytewise behavior. The [wide-character path](crates/velc-mb/README.md)
follows musl: C/POSIX is bytewise, every other name selects UTF-8 and keeps
its name, and files found through `MUSL_LOCPATH` translate library messages. The [native SDK](abi/musl/README.md)
is a checked subset; independent compatibility tests still compile the same
C object against pinned musl declarations and link it to each runtime.

## Staging a private SDK

After `make build`, run `python3 tools/package_sdk.py create --stage target/velc --output velc-sdk.tar.gz` (a **new** destination). The deterministic archive contains the project's C driver, SDK headers, three startup objects, native archive and interpreter, checksums, and the per-symbol proof ledger. Build checks refuse a stale source or changed runtime artifact. No host installation or registry publication occurs. See [using the relocatable SDK](docs/SDK-BUNDLE.md); regenerate dynamically linked executables if the SDK moves.

## Running a dynamically linked executable

After building, reuse the previous example:

```sh
tools/velc-cc --velc-dynamic -O2 target/example/hello.c -o target/example/hello-dyn
readelf -lWd target/example/hello-dyn   # local PT_INTERP and one NEEDED libc.so
target/example/hello-dyn
make interpreter
```

The driver embeds the absolute local interpreter path. Rebuild the application
if the directory moves. This profile deliberately does not search the host
for objects. Startup accepts one dependent program with the supported native
ELF, eager binding and initial TLS model. The comparison uses the **same
PIE bytes**, not just the same source, under the two private interpreters.
It also checks actual application and library inodes and no additional
file-backed mappings while the controlled process is running.

For a trusted local module, use `tools/velc-cc -shared -O2 extension.c -o
extension.so`, then call `dlopen("./extension.so", RTLD_NOW | RTLD_LOCAL)`
from a dynamically linked client. The bounded [module profile](crates/velc-loader/README.md)
supports independent DSOs and acyclic local dependency graphs of up to eight images
under exact dollar-ORIGIN runpaths. Runtime and startup handle shared descendants.
Runtime graph tests run on guarded 16 KiB stacks; symbol lookup, promotion, initialization and original SQLite/zlib plugins are paired against musl. This is not general-purpose library search.
The [same-ELF sibling tests](tests/chain/README.md) check initialization
order, handle and global lookup, and fail-closed allocation rollback. General-dynamic TLS for local DSOs is covered by paired tests; loaded initial-exec TLS is rejected. A successful `dlclose` does **not**
unload storage or run the destructors. The test harness compares two
unchanged plugin/application pairs against pinned musl and links another
pair entirely with the candidate SDK. It checks all three live image inodes,
permissions and RELRO, including after a deliberately unresolved import is
rejected. Static executables retain musl's unsupported-open behavior.

## Upstream applications

Run **make applications** after bootstrapping and creating the reference prefix.
It fetches a pinned BusyBox v1.37.0 Git tag and installs the pinned Rust
standard library for x86_64-unknown-linux-musl in this project's rustup tree.

- The upstream **BusyBox** tests change only generated configuration. The
  single-echo profile checks nine cases, and a second multicall binary runs
  cat, echo, false and true across eighteen cases, including binary content,
  a missing file and stderr. Both sides link identical upstream application
  objects via direct GNU ld. A third multicall build exercises **19 applets
  in 56 cases**: basename, cat, cut, dirname, echo, false, fold, head, pwd,
  readlink, realpath, sleep, sort, tail, tee, tr, true, uniq and wc. Each
  comparison includes exit status and binary stdout and stderr. A fourth
  [field suite](evidence/busybox-field.json) links **74 applets** into a
  single binary. It covers 156 cases, including 20 checks of resulting
  filesystem state in isolated fixtures and decode checks against known
  original data. These are overlapping applet sets, not additive counts.
  GPL application
  sources and binaries stay out of this release. See the [single](evidence/busybox-echo.json),
  [basic](evidence/busybox-basic.json) and [utilities](evidence/busybox-utilities.json)
  reports.
- Three additional builds run the [basic](evidence/busybox-dynamic-basic.json)
  and [field](evidence/busybox-dynamic-field.json) profiles and a
  [GNU-hash-only field variant](evidence/busybox-dynamic-field-gnu.json)
  with ordinary PIE data copies,
  without changing the application between providers. Each binary names only
  `libc.so`. The private interpreter link selects musl or velc; removing
  this link must prevent execution. A waiting `cat` additionally checks the
  live file-backed mappings. The dynamic cases repeat the static scenarios,
  not additional applet coverage.
- The **Rust std** tests each produce one real fat-LTO application object.
  They run a hello program and a second program exercising Unicode argv,
  environment lookup, vector sorting, file operations, canonicalization
  and monotonic timestamps. A third local-only case uses Rust Command with
  self-exec, three pipes, and child exit status. The linker rejects unexpected inputs. Only
  the named CRT, the app, one libc archive, Rust compiler_builtins and
  LLVM libunwind are admitted. Rust's self-contained libc and CRT are
  excluded. See the [application report](evidence/rust-std.json).
- Static candidate links check that removing the runtime fails and that
  no system libc or interpreter participates. A passing application
  comparison is **not** general BusyBox, Rust std, or POSIX thread support.

The reader/writer lock checks cover process-shared contention (36,000 writes,
24,000 reads), deadlines, try operations and state transitions, not thread
creation or a proof of kernel scheduling. The static image iterator supports
one main image and its optional local-exec TLS image. There is no dynamically
loaded module in the static profile. The native dynamic profile separately
resolves symbols during relocation and supports the bounded local module
profile above. Native lifecycle and synchronization are checked for the documented subset; cancellation, robust and priority-inheritance locks, and full POSIX conformance are not provided.
The LP64 resource and PATH-exec tests modify only disposable child state;
the C and C.UTF-8 locale selectors are checked for initial and created threads.
Linux memory, path and signal delivery support is selective; see
[Linux scope](crates/velc-linux/README.md). The current signal implementation does not claim cancellation support.

## Targeted upstream libc-test and native threads

`make upstream` fetches one pinned source revision and requires all four
core and thirteen expanded cases to build, link, bind and pass on both
musl v1.2.6 and velc. This runner does not trust the upstream Makefile exit
status or count a missing, skipped, failed or timed-out case as passed.
`make thread-tests` compares native threads, mutex/conditions, once/barriers,
unnamed semaphores, FILE locking, TSD and concurrent TLS for the tested
settings. These are finite tests; atomics, the Linux kernel and assembly
remain trust boundaries rather than end-to-end concurrency proofs.

The process subset supports local `posix_spawn`/`posix_spawnp` file-action
and signal setup. Unsupported scheduling and reset-ID spawn flags fail
instead of claiming successful execution. Credential changes are accepted
only by the native single-thread gate; after a thread creation attempt
they fail with ENOTSUP unless running in a newly forked single-thread
child. Kernel authorization is unchanged. Tests use only invalid IDs,
invalid group count and an empty chroot path; no credential or root
directory was changed. Calls on raw externally cloned threads are
outside the managed-thread contract.

## RNG, calendar formatting and process descriptors

The static and native dynamic surfaces include musl-compatible deterministic
`rand`, `srand` and `rand_r` (not cryptographic); `strftime` for
the built-in C/POSIX time data; and six process/descriptor calls, including
`vfork` and `ttyname_r`. The paired static checks compare RNG streams and
guarded formatting records from the **same C object**. The native threaded
RNG check tests concurrent updates; it is not a linearizability proof.
Formatting does not imply support for locale objects or `strftime_l`.
See the module READMEs and proof ledger for kernel, pointer, assembly and
whole-function boundaries.

## Native event descriptors and wider application gate

The Linux x86-64 epoll, eventfd and timerfd subset is exercised with private
descriptors, a monotonic timer and exact C layouts. The cancellation subset
is limited to self mode and an explicit checkpoint; there is no public request,
type change, asynchronous delivery or cancellation of blocking calls. Passwd and
group lookups read the local files and then, like musl, ask a running nscd.
Native popen/pclose/system use the implemented FILE, process and signal paths;
tests execute only fixed, local shell commands. These names are not claims of
complete stdio/thread interaction, locale, or backend equivalence.

`make busybox-wide-report` rebuilds a pinned 115-applet BusyBox configuration
and records whether the exact same application object set links to each libc.
The link report is not a runtime test. `make busybox-wide-runtime` separately
compares 124 static semantic cases on 105 of those applets. Ten exclusions and
the limited semantics for some tested names are documented in the runtime report. Four selected cases
also ran on the same dynamic PIE under both interpreters. This is not execution
coverage of all 115 applets. The separate 74-applet runtime profile has 156 cases.

Scalar sqrt/sqrtf use native SSE2 and keep the proven zero/+infinity guard.
[The interleaved four-backend measurements](evidence/sqrt-throughput/report.json)
compare ordinary and special-containing hot data on one machine. The original
and tuned code differ in the destructive SSE destination register, not the
special-case policy; the numerical test compares 161,600 outputs and flags.
`python3 benches/sqrt_bench.py --help` describes the replay inputs.

The pinned functional matrix gates 48 cases in static and owned-interpreter
modes (96 rows per CPU profile). A separate numeric selection exercised 56 of
199 upstream math drivers in four pairings. 55 passed without diagnostics;
for `pow` both runtimes emitted the same 24 upstream diagnostic lines and
exited successfully. Neither result is the whole of libc-test, a proof of
correct rounding or a claim that the remaining surface is implemented.

## Reading the evidence

- [Checkpoint](evidence/checkpoint.json) describes actual local tests and
  build hashes, not a production certificate or a hosted CI report.
- [Missing ELF names](evidence/symbol-gaps.json) come from the exact reference.
  The [SDK report](evidence/sdk.json) includes 218 selected layout and constant
  records reproduced by native ET_EXEC, static PIE and owned-interpreter PIE.
  This does not cover every C type, flag, alias or calling convention.
- [Per-name proof coverage](evidence/proof-ledger.json) separates participating
  checks, assumptions and the remaining proof work for every exported name.
- [Assurance scope](verification/README.md) separates verified control logic
  from trusted operations, unverified code and external assumptions.
- [Memory measurements](evidence/dispatch/README.md) identify the specific
  builds measured. A [four-provider replay](evidence/memory-replay/README.md)
  includes all 672 hot and rotating profiles and highlights regressions.
  Do not transfer numbers to another build or CPU.
- `sha256sum --check evidence/source.sha256` checks the exact non-evidence
  source snapshot. In a Git working tree, `make evidence` reruns the local
  gates and refreshes the audit, without benchmarking or publishing.

## Finite compatibility and proof scope
The local resolver implements numeric input and local hosts/services files;
it does not provide DNS, NSS, network route ordering or AI_ADDRCONFIG.
Private PTY and filesystem fixtures cover selected terminal/access/status
interfaces without modifying a host terminal or identity. Numeric certificates
bound range-reduction workspace; they do not prove complete hardware
floating-point rounding or polynomial error. The arithmetic/bit proofs and
native reference comparisons are separate kinds of evidence.

[Paired native math timings](evidence/numeric-throughput/report.json) measure
six functions on one CPU from the preceding binary64 checkpoint (archive
`87bc5877fdc1`), not the current strengthened trig binary. Large sine and cosine
inputs and scalar pow lagged glibc there. A/A controls, input result hashes
and [raw samples](evidence/numeric-throughput/samples.csv) are included.

The newer [pow](evidence/pow-throughput/README.md) and
[large-range trigonometry](evidence/trig-throughput/README.md) changes have
separate paired baseline/candidate and identical-binary noise controls.
On the tested CPU, the large-range cosine median fell from 129 to 87 ns;
large-range sine from 130 to 93 ns. Glibc measured 66 and 59 ns on those
workloads. These are finite benchmark observations, not API-wide performance
guarantees or proofs of correctly rounded results.

The C++20 library-consumer gate uses a single ordinary C++ input per compile
mode, GCC constructor/finalizer objects, and no hosted C or C++ fallback.
It exercises headers and bounded algorithm/charconv facilities in static,
static PIE and owned dynamic configurations, not exceptions, RTTI or general
libstdc++ compatibility. Native SysV IPC is available; its explicitly
opt-in fixture creates only its own private queue, semaphore set and memory
segment and journals cleanup. Unchanged keyed upstream IPC tests are not run
in a shared namespace. The POSIX random state API is noncryptographic.

The validated narrow FILE scanner shares conversion policy with the string
scanner, including binary32/64 floating fields with preserved unread input.
The current streaming float buffer has a 64 KiB limit. Genuine binary80 string and narrow FILE fields use the bounded x87 path;
positional arguments, allocating conversions and wide scanning are not
supported by this frontend; their absence is not counted as parity.

Directory scanning accepts native select/order callbacks and transfers the
returned records to the caller. The private filesystem test compares 260
selected entries, both orders, and faults at 19 allocation steps against
pinned musl, including cleanup and a deliberately unchanged result pointer.
Local conversion supports genuinely bounded native binary80 and a tested
UTF/UCS/ASCII and ISO-page subset, not arbitrary stateful encodings.

### Wide scanning scope

Native `fwscanf`, `swscanf` and `wscanf` and their va_list forms share
wide literal/space matching, scalar widths and counts, scansets, suppressed
conversions, single-digit positional destinations, and integer, byte/wide
character/string and binary32/64/80 numeric conversions. Wide FILE scanning
holds the existing lock. Only the native numeric subcursor uses the ASCII-byte
view of that same FILE; it neither flips orientation nor converts via another
libc. Nonseekable lookahead uses the existing pushback transport.
`swscanf` instead drives an unbuffered, private stack FILE with at most one
encoded scalar in flight. It does not allocate to transcode or inspect the
entire string. An unencodable scalar requested by the scanner reports EILSEQ;
a trailing scalar never requested does not change the result. This deliberately
does not reproduce pinned musl's eager rejection of an invalid tail inside
its next transcoding chunk. Scanning can still inspect the one character
needed to decide whether a conversion ends.
The POSIX `m` allocation modifier returns ENOTSUP without treating it as an
ordinary output buffer. As with native narrow scanning, the floating token
buffer is limited to 64 KiB. C-argument destination sizes and irregular locales
remain outside checked contracts.
