# Native x86-64 allocator

The default native archive and owned libc use nine size classes through 4 KiB,
with up to 128 slabs each for 32 and 64 bytes and 32 each for the other seven
classes. Slabs are provisioned on demand. Aligned requests beyond the pool
alignment, larger objects, and bursts beyond that capacity use private direct
mappings. Normally two payload slabs per touched class may be kept warm (up to four after observed contention); higher-numbered
slabs are unmapped when their checked slot ledger becomes empty. The direct
profile (`tools/build.sh direct`, which makes `target/direct`)
omits pool synchronization. Do not interpose the allocator into a hosted libc.

All ten ABI functions require exact live allocation starts and the caller's
exclusive right to resize/free a block. Different threads may independently
allocate and transfer ownership under ordinary synchronization; no global
fairness or arbitrary invalid-pointer recovery is promised.

## Verification

The earlier optimized allocator stored its linked freelist in backing memory.
This version replaces that with an out-of-band stack of slot IDs. The array
payload is approximately 48 KiB across the nine primary classes; overflow descriptors and
their payloads are charged separately. No recycled C payload contains list pointers.
This is the actual compiled data structure, not a test-only ghost mirror.

- `SlotStack::empty` establishes the valid empty invariant. A valid state has
  unique recycled IDs strictly below the issued boundary; allocated/live IDs
  are issued IDs not present in the recycle stack.
- `take` returns an in-range previously non-live ID, making exactly that ID
  live; `put` accepts a live ID, makes it non-live, never changes other
  ownership status, never duplicates an ID, and does not exceed stack bounds.
- `range` proves the exact byte offset, 16-byte alignment, fitting the
  complete slot in its slab, and disjoint lower-numbered slot ranges.
  `take_offset` combines fresh/recycled issuance with range construction
  and proves a valid claim cannot disappear because address arithmetic
  rejected it. `slot_of` establishes the exact index on a valid success.
- `route` proves the chosen class is the smallest fitting capacity in the
  nine-entry size table. The Rust wrapper ties its compile-time classes to
  that table. `mapping_len`, `padding`, checked multiplication, mapped
  capacity arithmetic, and realloc copy bounds are properties of invoked
  production functions, not only of a separate simulation.

### Memory

The proofs also cover the memory itself. For each byte there is one right, a
vstd permission. The kernel gives the rights with a mapping, a class or a block
owns them, and only their owner can read, write, copy or unmap. Nothing of this
exists at run time.

- A block that is handed out is as long as asked for or longer, starts at a
  multiple of 16 and of the alignment asked for, and lies with its header inside
  the slab or the mapping that it came from (`Block::valid`, `allocated`).
- Two live blocks do not overlap, and neither has the header of the other in it
  (`apart` in `block.rs`). This holds for all sizes and any number of blocks.
- `free` finds the class or the mapping of a block from its header, and gives
  exactly the slot or the pages of this block back. The class then owns its whole
  slab again except the slots that the program has (`State::valid`), so an idle
  slab is unmapped only when no slot is live.
- `realloc` keeps the bytes up to the shorter length, whether the block stays,
  the kernel moves its pages or it is copied. If it fails the caller has the same
  block as before, with its header and bytes.
- `calloc` gives zeros, also in a slot or a mapping that was used before.

`guarded.rs` checks the class-state handoff. The owner's key carries the slot
that may check out the cell right, and the right must be returned before unlock.
A raw bridge still constructs the Rust reference from the right and records its
final contents when the reference ends. The lock's verified release/acquire
steps pass the slot to the next owner. The independent places that hand a
mapping or a class to another thread (`Drawer`, `Berth`) remain trusted;
`verification/orders.py` searches their orders. The entries for `malloc`, `free`, `realloc` and `malloc_usable_size` are
checked with erased arguments: `realloc` updates the caller's block on success
and leaves it alone on failure; the size query only borrows it. The walk over
all locks for fork and the other entries are ordinary Rust. They test for
replacement or call a public, replaceable name without a verified contract
for that call. That a pointer given to `free` is a live block is the promise
of the caller. A wrong pointer
is not found out: only an address that is no slot of the class is ignored, but
the header in front of the pointer is believed and a second `free` is not
noticed. The promises of the kernel and the caller are A1 to A9 in the
[list of assumptions](../../docs/assumptions.md).

When a class runs out of slots, the allocator falls back to direct mapping.
Additional descriptors are published once and stay mapped;
two warm slabs per class are normally retained, up to four on a contended class. Other payload mappings are returned
only when the checked slot-set transition establishes that no slot is live.
The header points at the actual stable owner even when a different thread
frees the block. Alignment behaviour is unchanged.

The five [rows of idle direct mappings](../../tests/allocator-map-reuse/README.md)
can retain 4016 KiB on 4 KiB pages, 5824 KiB on 16 KiB pages and 12032 KiB on
64 KiB pages (formerly 96, 128 and 256 KiB respectively). These are separate
from live blocks and small pools. The allocator does not give these mappings
back under memory pressure. They count against address-space limits and can
cause an allocation to fail even after the application has freed the blocks.

Verification does not cover the kernel, the order of atomic publication or
what the C caller does with a block. A full fork-safety guarantee is not claimed. The bounded number of
class descriptors trades a small amount of process-lifetime metadata for stable
ownership and less mmap/munmap work during bursts.

## Ordinary fork

After user prepare callbacks and before the kernel fork, velc freezes new
descriptor publication, then locks each existing pool in a fixed order. Both
return paths unlock the stable owner list in the same order before running
user callbacks. Allocation/free normally owns at most one class; the publication
path does not acquire a class while publishing. Direct mappings have no pool
locks. The coordinate function covers all 7×32 + 2×128 banks;
atomic exclusion, C object liveness, kernel VM snapshots and progress are trust
boundaries. The isolated native test compares actual parent/child allocations
and 11,000 live inherited slots, plus a separate instrumented interleaving that
cannot finish until fork has observed a genuinely held class lock. These are
allocator-specific guarantees for ordinary fork, not permission to use
arbitrary non-async-signal-safe functions after fork. `_Fork` and `vfork` do
not invoke these callbacks or acquire these locks.

## Adaptive sharding performance

An actual contended allocation switches that size class to as many as four
thread-selected allocation hints. The low two native TID bits choose a lane;
collisions are safe because all class state is still locked. The original
header remains authoritative for a free by another thread. Hints cannot
unlock, retire or replace a descriptor. A single task with no contention uses
the original primary class directly without consulting the thread pointer.
Newly published banks 2 and 3 may stay warm after contention; preexisting
trimmable banks are not promoted. This can retain up to two more payload
slabs per affected class (up to 3 MiB more across all nine). Other banks
keep the original last-live-slot reclamation. Contention does not change the
number of banks available to a class.

Optional repeatable timing: `bash tests/alloc-contention/bench.sh BASE CORE`
on Linux with at least four allowed CPUs, GCC/glibc plus the pinned musl
toolchain. One untouched C object serves all implementations, including an
identical old-binary A/A control. Reports wall-clock ns per allocation/free
pair across rendezvoused pthreads, not latency per individual call. Distinct
free patterns, durations, core scheduling, live bursts, and cross-thread frees
can change the result; no universal glibc-or-better claim. See
`tests/alloc-contention/observations.md` for one measured scope.

The x86-64 Linux BSD/GNU `memalign` and `valloc` names have the pinned strong ELF binding. The former admits zero alignment and lengths not divisible by alignment like the pinned `aligned_alloc`; the latter requests the native 4096-byte base page. The executable common request classifier proves invalid-mask, carrier overflow, maximum alignment and padded-size decisions; actually obtaining memory from Linux is not part of the proof.

### Bursts of small allocations

The 32- and 64-byte capacity classes can lazily publish 128 slab descriptors
each; the other seven retain 32. A small SQLite index-construction workload
ran out of slots in those two classes long before it ran out of address space,
turning many 32- and 40-byte requests into individual page mappings. No extra
payload slab is allocated in anticipation. Returning the last live object
still trims a cold slab; the existing limit on warm slabs is unchanged. The
bounded scalar registry grows by 6,912 bytes on this target. A previously
needed descriptor may remain allocated even after its payload is trimmed.

The verified class size, wrap, and fork coordinates cover the 480
possible banks. Native mapping, atomics and validity of caller-provided
pointers are still trust boundaries. The small-surge test holds 320,020
initialized simultaneous objects in a child process with a 128 MiB virtual
memory limit and exercises ordinary fork. This is not an exhaustion-free
allocator; larger or differently distributed workloads can still fall back.
