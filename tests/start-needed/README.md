Linux x86-64 startup accepts libc and an acyclic graph of up to eight local
shared objects. Each dependency name is a basename on the referring object's
explicit $ORIGIN path, anchored in /proc/self/exe for the executable. No
current-directory or environment fallback. Files are regular, final symlinks
are not followed. The executable's native initial-exec TLS is supported.
Multiple DSOs in the startup graph may each have private local-dynamic TLS. Numbering follows discovery order even though relocations are completed in reverse order. Publication waits until executable and DSOs all have relocated; user constructors run later. Public/preemptible DSO TLS, TLSDESC, cycles and general symbol-version resolution are not supported. Library exports must be disjoint from libc.
Ordinary global symbol resolution checks the app first, then DSOs in loading
order; DT_SYMBOLIC definitions bind to their owner. Forward publication and
dependency-first constructor execution are separate; destructors unwind in reverse
completion order. Application hooks precede DSO finalization. Registered
modules stay pinned. Later dlopen has its own policy.

Tests cover 2/3/8-level chains with default preemption and exact device/inode
ownership, real linked zlib behind a relay DSO, missing dependencies, and
refusal of a 9-level chain. A separate native case checks executable initial
TLS, relocated template pointers, private leaf TLS and six threads. Verus
checks actual symbol-index and owner-address bounds, first-supply decisions,
publication and initialization indices. Kernel mapping, immutable backing files,
raw ELF pointer ownership and ABI callback effects are trust boundaries, not
end-to-end proofs. This is not the full musl loader.

The executable may directly depend on up to eight local roots. At startup every local DSO may itself declare multiple sibling dependencies and parents may share their mappings: symbol scope and module IDs use breadth-first order, initialization uses dependency order and each mapped DSO is initialized once. The accepted schedule is a checked permutation with each child's index present earlier than its parent. Cycles and an aggregate count above eight terminate before callbacks rather than silently taking a different provider. Stock SQLite and zlib are exercised as two independent roots under both link orders.

The process retains each startup DSO's ordered links for breadth-first qualified
handle lookup and NOLOAD/global promotion. Later ordinary dlopen still admits
a newly mapped chain only, but can borrow an existing startup subtree inside
the same combined bound. Generic environment-driven library search, cyclic
graphs, arbitrary external TLS and unloading are not included. The graph gate
checks actual transitive handle inclusion *and* exclusion and competing
definitions from different branches, using the same native executable bytes.

The ordinary CRT's two public lifecycle names may appear in the
interpreter and a leaf. A separate collision fixture compiles ordinary
source twice without editing ELF files: one leaf adds a second genuine
public abs, and the other exports the conventional _init while using a
different GNU ld DT_INIT hook. It confirms the ELF identities directly
and requires refusal before any constructor output. Pinned musl runs
both variants; this records the still-narrow velc admission boundary
rather than presenting these refusals as general musl parity.

The separate runtime test uses GNU's ordinary CRT and a C function-pointer
initializer with a resolved R_X86_64_64 relocation. Both owners accept the
otherwise identical unambiguous plugin, and musl admits the symbol-bearing
variant. The owned loader deliberately refuses that ambiguous lookup even
for tag-matching lifecycle entries, without invoking the pointer.
