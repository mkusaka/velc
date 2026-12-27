# Restricted native static PIE

`tools/velc-cc -static-pie` selects the project's own rcrt1 and a GNU ld
static position-independent link. A kernel-loaded ET_DYN image computes
its load bias, processes local x86-64 RELATIVE entries, seals GNU RELRO
using mprotect and then transfers to the same startup and local-exec TLS
logic used by the static runtime. No external interpreter, foreign CRT,
runtime symbol resolution, PLT imports, packed RELR, text relocations or
foreign libc are part of this path.

This is a build profile for a trusted, freshly linked application, not a
validator for arbitrary ELF inputs. It relies on the supplied native ELF
layout, a single writable load area, page-granular RELRO and the kernel's
valid initial mappings. The pre-relocation object is inspected for
unexpected calls, imports, TLS and relocation types. Bounded numeric
logic is checked in the emitted Verus object. Assembly, raw accesses,
foreign memory, compiler lowering, system calls and kernel state are
trusted and tested separately.

`make pie` compares the exact same application object against the pinned
reference and the candidate, exercises initialization, termination, TLS,
allocation and relocated data, and checks direct and split SDK links.
Live mapping tests observe page protections and altered fixtures check
that unsupported metadata is rejected before main. Do not use this path
to execute untrusted images or install it as a system loader.

## AArch64

musl starts every static PIE that a linker makes without special options, and
so does this unit on AArch64: headers inside the text segment, no RELRO, no
BIND_NOW, an executable stack, RELR tables, and the two writable segments of
lld. Symbolic relocations, IFUNC and text relocations are still refused.
`tests/aarch64/process/run.py` starts programs linked with 21 option sets under
both libraries.
