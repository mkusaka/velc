The direct and linear tests build their own ordinary, local DSOs and a single
unmodified application ELF that runs under the reference and candidate
interpreters. The runtime supports up to eight images in a single acyclic
chain, one validated dependency basename per image, exact dollar-ORIGIN
runpaths and no network, environment search, or implicit system-directory
search. Already-published suffixes are reused; global promotion reaches
the full local suffix. New objects are relocated before insertion:
constructors run deepest first, destruction in reverse completion order.
A failed prepare/relocation discards newly owned mappings; no prior mapping
is removed. Each loaded image remains persistent as in the original profile.

`linear.sh` runs 36 fresh same-ELF cases: each depth 1..8 and every already
loaded proper suffix. Checks include a genuine relocation from each nonleaf
to the leaf, handle and default scope, promotion, device/inode attribution
and exact ctor/dtor events. A reference-only nine-image positive control
documents two deliberate candidate refusals. `check.sh` continues to
exercise missing normal files, failure before constructors, and map rollback.

Verified claims include table lookup bounds, numeric slots, publication
index arithmetic and capacity. Kernel memory effects, staging ownership,
pointer lifetimes, global locking and constructor effects are not completely
proved. Branching/cyclic graphs, upward interposition between local objects,
startup graph loading, imported dependency TLS, system search, and general
unloading are not implemented by this change.
