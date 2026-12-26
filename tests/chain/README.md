The direct and linear tests build their own ordinary, local DSOs and a single
unmodified application ELF that runs with musl and with velc as interpreter.
An object that is loaded already is used again; a promotion to the global scope
reaches all it depends on. Objects are relocated before one of them runs:
constructors run deepest first, destructors in the reverse order. A failed
load removes the mappings that it made and none that was there before.

`linear.sh` runs 45 same-ELF cases: each depth 1..9 and every already loaded
proper suffix. It checks a real relocation from each object to the leaf, handle
and default scope, promotion, device and inode of each owner, and the exact
order of constructors and destructors. `check.sh` has missing files, failure
before constructors and the removal of mappings.
