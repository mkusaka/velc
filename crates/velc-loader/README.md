# Owned Linux x86-64 ELF interpreter

The native `libc.so` and the in-process test `libvelc.so` are different.
Use only a private application interpreter path with trusted, unprivileged
programs matching this profile. **Never install globally** or load this
runtime into a process whose TLS belongs to another libc.

## Startup and relocation

1. The kernel maps a PIE application and the single interpreter. Before
   using the GOT, the entry saves the original stack and applies only the
   symbol-free RELATIVE prefix of the interpreter's own relocation table.
2. The second stage checks credentials, ELF load windows, dynamic metadata,
   and symbol and relocation ranges. The runtime must have no dependencies;
   the application must need precisely `libc.so`. The provider's remaining
   slots are checked GLOB_DAT data lookups, with an application definition
   taking precedence. The provider is then sealed. Functions bind locally.
3. The application is relocated before any application call. A data COPY
   requires same-name, equal-size, disjoint storage, the symbol address as
   its exact destination, and zero addend. For mutable globals the provider
   must use this address too: initializing the application copy once is not
   enough for `environ`, `optind` or `tzname`. The test changes each in both
   directions. Init/fini pointers must lie in the application's executable
   text. The application RELRO region is sealed before entering AT_ENTRY.
4. Its startup calls `__libc_start_main`. The runtime checks the handoff,
   creates the initial TLS image and invokes constructors, main, exit
   handlers and destructors. `dladdr` and `dl_iterate_phdr` inspect both
   loaded images and expose the optional VDSO mapping.

## Bounds

LP64 little endian Linux, 4 KiB base pages, GNU ld-style PIE, one
writable load region, page-ending GNU RELRO, no text
relocations. The runtime has a SysV index. An application may also have
only a GNU index when .dynsym is immediately followed by .dynstr. The
loader checks GNU header, bucket and final chain extents, not all Bloom
filter contents. A lazy-PLT request is accepted but imports are resolved
**eagerly**, including required functions the application may never call.
The supported AMD64 RELA set is RELATIVE, 64, GLOB_DAT, JUMP_SLOT and
the checked data COPY profile. There are no versions, IFUNC resolvers,
general startup dependency graphs, symbol versioning or lazy resolver.

`make interpreter` executes six unchanged paired program images under
pinned musl and velc, plus four native links on each CPU profile. It checks
ordinary GCC -fPIE and -fPIC clients, app/library inode pairs, no foreign
file-backed mappings, constructor order, TLS, GOT and COPY globals, PHDR,
dladdr, RELRO, W^X and 22 synthetic rejection controls. The field BusyBox
tests include both PIC/eager and compiler-style PIE/GNU-only variants.

Verus proves for every content of a file that each read of a header or a
table lies in pages that were mapped to be read, that each relocation
writes only into the writable segment of its own image, and that a failed
load gives back only what it mapped and allocated, and that at most once;
that it forgets nothing is tested, not proved. Which image a number
names, and the order of constructors, are proved in the same way. The
kernel, assembly, the table of published images (a `static mut`), what a
called constructor does and that nobody changes a mapped file are trusted:
see E11 to E18 of `docs/assumptions.md`. `tests/loader/damaged.sh` damages
each word of the metadata of a component in turn; the process must survive.


## Executable startup TLS

The main executable may use initial-exec offsets for its own defined TLS
symbols. The loader computes x86-64 variant II TP-relative displacements
from the same residue-padded template size used by startup and worker
initialization. A signed addend is accepted only when the resulting
offset remains within that executable TLS template. This does not admit
initial-exec TLS in loaded objects, imported/provider TLS offsets,
lazy TLS relocation, or TLSDESC.

## Local components

Only the owned interpreter installs the lookup hooks used by the dl API.
Each application/provider (and, where present, VDSO) has a stable link-map
prefix. For an ordinary post-startup load, use a path with a slash to a
trusted, immutable regular file. Do not allow concurrent changes to this
file or load untrusted code. There is no LD_LIBRARY_PATH, RPATH,
preload, version negotiation, auditing or directory search. The only
RUNPATH profile is the exact literal dollar-ORIGIN for a checked sibling.

* At most 32 additional components per process, each file and image at
  most 512 MiB, up to 256 program headers and 3 or 4 ordered page-separated
  loads. No PT_INTERP or executable stack. Supported GNU/SysV hash
  profiles match those above. Independently loaded local DSOs support
  their own general-/local-dynamic TLS using an owned DTV. Initial-exec
  loaded TLS and imported dependency TLS are rejected. A component may
  name libc.so and one basename-only regular sibling, with a literal
  dollar-ORIGIN runpath; the sibling must itself be a leaf. This pair
  path does not install new TLS descriptors and does not follow a sibling
  symlink. Missing or unsupported dependencies fail before publication.
* The component loader sizes an inaccessible anonymous reservation first.
  Verified code bounds each replacement mapping inside this reservation
  and the initialized bytes inside the file. It handles the zero suffix
  of a writable partial page and any wholly anonymous BSS pages separately.
  Eager relocation, callback checks and RELRO precede publication. On a
  pre-publication error it releases private reservations and name storage.
  Dependency constructors run only after both images have bound. Kernel
  mapping, rollback effects and template stability remain assumptions.
* Lookups distinguish ordinary image handles, RTLD_DEFAULT and RTLD_NEXT.
  Explicit handles see own definitions, the direct sibling when present,
  and libc when needed. The supported component import order is the
  executable, provider, own definitions and the eligible sibling. Scope
  is limited to the paired, tested profile, not arbitrary interposition
  or kernel VDSO symbols. The registry uses serialized native ownership
  and is not async-signal safe.
* Successful loads live until exit. Existing handles are reused by name or
  file identity. The observed destructor order is reverse completion order,
  not enforced by dlclose. Foreign constructor failures are not recoverable.
* `tests/loader` drives a GNU-only eager module and a both-hash lazy-requested
  input under each runtime, exercising both lookup directions, writable
  exported data, BSS across pages, file identity, LOCAL-to-GLOBAL promotion,
  PHDR and dladdr, and 36 failed unresolved loads per run before success.
  A third pair is linked solely with this SDK. Live maps must show only
  the executable, interpreter and component as file-backed images, no W+X
  mapping and read-only RELRO on all three.

For runtime-loaded ELF objects, logical writable and RELRO bytes are distinct
from the last partial page on which Linux applies protection. GNU ld may
round PT_GNU_RELRO past the end of the last PT_LOAD on that same page.
The checked intersection limits all byte accesses to the actual segment.
Only mprotect receives the separate validated page span. Extra pages or
non-plugin extensions remain rejected. The unmodified zlib 1.3.1 library
exercises this layout in the native application suite.

## Runtime sibling graphs

A post-startup load may introduce an acyclic graph of at most eight DSOs in the root's breadth-first closure, including previously loaded dependencies. Descriptors and constructor calls are withheld until the entire new group has relocated. A qualified handle searches its own closure. The multi-edge path binds against the executable, libc, earlier global providers (in registry order) and this group in breadth-first order, with a previously selected provider retained. Public overlap with libc and new TLS-bearing members in a multi-edge transaction remain unsupported. Single DSO and the previous linear loading routes retain their existing profiles. No arbitrary library paths, untrusted inputs or cycle support are claimed.

The checked code constructs the exact sibling name and handles short paths without heap allocation, validates the initialization order, checks new/public slot calculations, and preserves the true lookup prefix. Raw ELF and OS effects, memory ownership, callback/concurrency effects and end-to-end loader correctness are not mechanically discharged. Real fixtures cover shared DAGs on a guarded 16 KiB thread, borrowing a preloaded local or global DSO, missing-file rollback and retry, qualified lookup, visibility promotion and reverse finalization. Stock SQLite and zlib also run as RTLD_LOCAL dependencies of a third DSO in both NEEDED orders.
