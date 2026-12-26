# Native Linux x86-64 general-dynamic TLS between startup DSOs

This gate runs six variants of an otherwise identical PIE against pinned musl
and velc. Two ordinary C TLS relocations are emitted by the system linker for
each imported variable. The provider and consumer both access those variables
in dependent constructors, the main thread and four concurrently live
threads. The provider has initialized and zero-fill TLS, and the importing
DSO and PIE independently vary whether they have their own TLS templates.
Two of the variants import distinct strong TLS definitions with identical ELF SysV name hashes and distinct verified TLS offsets. A hash filter cannot substitute one name for the other.
The fixtures check module IDs, per-thread address identity, independent
copies, and data; they use no ambient files.

`collision-control` has two definitions of one name. The first in the global
order is taken, as by musl.
