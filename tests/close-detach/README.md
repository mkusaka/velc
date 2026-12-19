# Ordinary FILE close and global flush

Open-list traversal and unlink are both protected by REGISTRY. An ordinary
owned FILE is unlinked only after previous traversals release the lock;
later traversals cannot see that node. After unlink the descriptor flush,
cookie/descriptor close and storage cleanup run without the registry lock,
so unrelated stream creation can progress during a blocking close callback.
The FILE's own lock is dropped before deallocating its containing FILE.
Permanent streams use their own lock where global flush can still see them.
Popen and pclose retain prior global descriptor-inheritance coordination.

The proof covers executable ownership-based routing, not the kernel, actual
mutex histories, alias/provenance or end-to-end graph invariants. Concurrent
destruction/access of the same FILE and reentrant use of the closing FILE
are not supported. This does not redesign global-flush lock order or claim
arbitrary callback progress. The exact musl differential covers separate
valid FILE ownership, including an independent open/write/close while a
cookie callback is suspended and 600 concurrent stream lifetimes while
another thread calls fflush(NULL).
