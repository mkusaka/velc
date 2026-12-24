# Dynamic linker of the AArch64 runtime

`libc.so` is one file: the C library, the program interpreter and, when it is
executed itself, the tool that runs or lists a program. This crate is linked
into that file only. It replaces the restricted x86_64 loader in
`velc-loader`, which stays the interpreter on x86_64.

| File | Purpose |
|---|---|
| `start.rs`, `start_aarch64.S` | self-relocation, program or command startup |
| `load.rs` | path search, mapping, dependencies, module numbers |
| `lookup.rs`, `reloc.rs` | symbol scopes, versions, relocation, lazy retries |
| `run.rs` | constructor order, destructors, locks, fork |
| `api.rs` | `dlopen`, handle queries, `dladdr`, `dl_iterate_phdr` |
| `plan.rs` | page, TLS placement and hash arithmetic |
| `dynamic.list` | names that a program may define instead of `libc.so` |

`velc-rt/src/loaded.rs` owns the thread records. Modules present at startup
use the static block of each thread. Later modules are created by each thread
on first use, through `__tls_get_addr` or a TLS descriptor.

## Differences from musl

* A thread that cannot allocate the TLS image of a loaded module ends the
  process on first use. musl reserves the memory for all threads in `dlopen`.
* Unused parts of writable pages are not given to the allocator.

## Evidence

Only `plan.rs` is proved. The ELF contents, mappings, relocation writes,
constructor order and locking are **not** proved. `tests/aarch64/dynamic` and
the dynamic mode of `tests/aarch64/upstream` run the same ELF files under both
interpreters.
