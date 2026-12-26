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
| `mapping.rs` | mapping of a file, whose numbers nobody has checked |
| `stores.rs` | what each type of relocation reads and stores |
| `records.rs`, `relr.rs` | program headers, dynamic section, relocation and function tables |
| `tables.rs` | search in symbol, hash and version tables |
| `shelf.rs`, `memory.rs`, `paths.rs` | arrays of the linker, reads of described memory, `$ORIGIN` |
| `plan.rs` | page, TLS placement and hash arithmetic |
| `dynamic.list` | names that a program may define instead of `libc.so` |

`velc-rt/src/loaded.rs` owns the thread records. Modules present at startup
use the static block of each thread. Later modules are created by each thread
on first use, through `__tls_get_addr` or a TLS descriptor.

## Differences from musl

* A thread that cannot allocate the TLS image of a loaded module ends the
  process on first use. musl reserves the memory for all threads in `dlopen`.
* Unused parts of writable pages are not given to the allocator.
* These files are refused with `ENOEXEC`. musl reads or writes memory next to
  the file's own then, and mostly ends the process:
  * a segment whose addresses overflow or do not lie between the lowest and the
    highest page of the file;
  * a dynamic section that does not end inside that range;
  * a thread-local template outside of it, or longer than its memory;
  * program headers that do not all lie in the bytes that were read for them.
* `dl_iterate_phdr` gives no program headers if the file says that they are in
  a segment and they do not fit there.

## Evidence

Verus proves for every content of a file, up to the moment when it is mapped:

* the headers are read only from the bytes that the kernel stored;
* no page is replaced, no byte cleared and no word of the dynamic section read
  outside of the range that the kernel gave for this file, and nothing stays mapped
  after an error;
* what the file does not fill of a writable segment is cleared or comes from new
  pages, and the thread-local template lies in the range.

It also proves that lists of dependencies, the constructor queue, waiting imports,
expanded paths and the table of thread-local modules are never used outside of
their memory, whatever count the file gives; that `$ORIGIN` is expanded as
specified; and that dynamic sections, header tables, relocation tables and
function arrays are read only up to their end.

A mapped file is trusted, and musl trusts it in the same places. `tables.rs` states
what its symbol, string, hash and version tables have to keep. Under these
conditions, which are written as `Image::describes`, a search reads only cells of
the tables, ends, and gives a symbol with the wanted name, a defined one if that was
asked for. A relocation may write anywhere, because the file says where. That
`relr.rs` writes only to places that the table names is proved. For every other type
of relocation `stores.rs` proves place, width and value as the ABI has them, from
the base, the addend and the address, value, module and block of the definition.
That `reloc.rs` finds the right definition is not proved, and neither are the graph of
objects, the search along paths, constructor order, locks and `start.rs`.
[docs/assumptions.md](../../docs/assumptions.md) lists what the proofs take for
granted.

The searches in the tables are safe functions that ask nothing of the caller:
`Text` is a string and `Readable` a set of tables of which the caller of their one
unsafe constructor said so.

The list of objects is not proved, and with the pinned Verus it should not be.
A permission there covers a whole object, and a field is reached only through a
reference to the whole. But `visitor` and `constructed` belong to the lock of the
constructors and the other fields to the lock of the loader, so two threads use
one object at a time, and such references would overlap. Raw borrows of a field,
`offset_of!` and `static mut` are not supported. So about 300 uses of 34 fields of
an object and 21 of the state would go through trusted accessors, with permissions
that trusted versions of the two locks and of the startup hand out: a proof about
those contracts, not about this code. Two reads could not be covered at all,
because they take no lock, as in musl (E9). To change this, an object would have to
be divided into one part for each lock and one that is never written after the
object is listed.

`tests/aarch64/dynamic` and the dynamic mode of `tests/aarch64/upstream` run the
same ELF files under both interpreters, `damaged_headers` and `refused_headers`
with wrong numbers.
