# Dynamic linker

`libc.so` is one file: the C library, the program interpreter and, when it is
executed itself, the tool that runs or lists a program. This crate is linked
into that file only.

| File | Purpose |
|---|---|
| `start.rs`, `start_*.S` | self-relocation, program or command startup |
| `machine_*.rs`, `tlsdesc_*.S` | what the ABI decides: relocation types, place of thread-local data |
| `load.rs` | path search, mapping, dependencies, module numbers |
| `lookup.rs`, `reloc.rs` | symbol scopes, versions, relocation, lazy retries |
| `run.rs` | constructor order, destructors, locks, fork |
| `api.rs` | `dlopen`, handle queries, `dladdr`, `dl_iterate_phdr` |
| `mapping.rs` | mapping of a file, whose numbers nobody has checked |
| `audit.rs` | x86-64 only: check of a mapped file before its first use |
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

* `dlopen` reserves the memory for the thread-local data of all threads, as in
  musl. Only a thread that this library did not create can find none left at its
  first use, and then the process ends.
* Unused parts of writable pages are not given to the allocator.
* A copy relocation without a definition, or with one that overlaps the copy, is an
  error. musl ends with SIGSEGV or copies what it finds.
* `DT_DEBUG` is not stored into a dynamic section that is read-only, and RELRO is opened
  for an import that a later `dlopen` defines. musl ends with SIGSEGV in both cases.
* These files are refused with `ENOEXEC`. musl reads or writes memory next to
  the file's own then, and mostly ends the process:
  * a segment whose addresses overflow or do not lie between the lowest and the
    highest page of the file;
  * a dynamic section that does not end inside that range;
  * a thread-local template outside of it, or longer than its memory;
  * program headers that do not all lie in the bytes that were read for them.
* x86-64 also refuses these before anything of the file runs. musl reads or writes
  outside of the object then, or goes on by luck:
  * a file that ends before the bytes of a segment do, or before the page in which a
    writable segment without bytes starts (musl clears the rest of that page), segments
    that share a page or are not in order, a segment whose address and offset differ in
    the page, and one larger than the address space (`ENOMEM`);
  * symbol, string, hash and version tables that are not in a readable segment, whose
    chains do not end, or whose names are no strings;
  * a relocation that names no symbol, or writes outside of the writable segments or
    over the tables, the dynamic section, the program headers and the path of the
    interpreter;
  * a table of relocations without its size, or a part of a relocation;
  * a relocation of a local symbol without a definition, a copy that is not at its own
    symbol, and an import of a function or address with an addend;
  * a copied symbol whose definition is shorter than the copy;
  * an entry point (unless the file is only listed), constructors and destructors that
    are not in an executable segment;
  * a program without PT_PHDR that is not at its own addresses, or whose thread-local
    template is longer than its memory;
  * a program to list whose interpreter has no path in a segment.

  DT_SYMBOLIC is ignored, as in musl. AArch64 believes a mapped file as musl does.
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

On x86-64 the check of a mapped file is proved: for every content it reads only memory
of the object. For an object that passes, the dynamic section at its address gives tables
that keep `Image::describes`, and each relocation at the address of its table names a
symbol and writes only where the list above allows it (`settled`). That the headers can be
mapped as they say is proved as well (`arranged`). The checks of copies, constructors and
strings outside of the tables are tested, not proved. No proof joins the check and the
later use: `reloc.rs` and `start.rs` give the promises that `stores.rs` and `records.rs`
name (`named`, `defined`, `given`, `ended`, `lent`), and no proved function can.

On AArch64 a mapped file is trusted, and musl trusts it in the same places. `tables.rs` states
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
with wrong numbers. `tests/loader/crafted.py` makes the files that once passed the checks
and ended the process, and runs them under both interpreters on both machines.
