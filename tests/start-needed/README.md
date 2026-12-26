Startup on x86-64 with shared objects that the program names, compared with musl
on the same ELF files.

`check.sh` has one sibling: symbols of the program come first, the leaf is
found through $ORIGIN and not through the current directory, and a missing file
is reported as by musl. `tls.sh` has the thread-local storage of the program and
of two siblings, whose modules are numbered in the order of discovery while the
relocations go in the reverse order, with strong and weak public definitions and
six threads. The tests of ../start-chain have chains of 2, 3, 8 and 9 objects and
zlib behind a relay, those of ../start-dag and ../start-forest several siblings
with shared dependencies, up to 40 objects, a cycle, and SQLite with zlib under
both link orders.

`lifecycle-boundary.sh` builds a leaf with a public abs of its own, and one that
exports _init while DT_INIT is another function. `runtime-ambiguous.sh` loads a
plugin whose initializer is a function pointer with a relocation against _init.
Both files are ordinary linker output and run as with musl.
