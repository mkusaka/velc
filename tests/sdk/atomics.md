# C11/C17 atomics

velc has no `stdatomic.h`, as musl: the header is the compiler's. `velc-cc`
searches the compiler's own directory after the headers of velc, as `musl-gcc`
does, and never the headers of the host.

Atomic objects of 1, 2, 4 and 8 bytes need no library. Larger ones need
libatomic, which velc and musl do not have; `atomic_is_lock_free` can need it too. The
test runs the small ones and shows that a program with the large ones does not
link.
