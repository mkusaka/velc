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

Support is restricted to unique default-visibility strong TLS definitions
in already admitted startup DSOs. The main image and libc cannot supply these
imports. A name-bearing relocation rejects duplicate or incompatible visible
definitions, including non-TLS definitions, rather than choosing preemption.
Private local/hidden TLS, main-image initial-exec support and already admitted
single-DSO runtime behavior are unchanged. There are no new runtime-loaded
group, TLSDESC, general interposition or executable TLS-import guarantees.
Raw mapped ELF, the contents of DTVs, and the correspondence of mapped ELF
tables to the loader's admitted modules remain explicit trust boundaries.


For admitted successful public GD relocations, the verified result identifies a named
provider row, its in-bounds offset and extent, and the module ID or signed-addend
offset actually returned. The symbol-table profile checker accepts exactly when
every nonzero-index row passes its eligibility predicate. These are scoped
soundness guarantees, not completeness for arbitrary ELF or dynamic linking.
