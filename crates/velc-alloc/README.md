# Native x86-64 allocator

The default native archive and owned libc use nine size classes through 4 KiB,
each with up to 32 lazily provisioned slabs. Aligned requests beyond the pool
alignment, larger objects, and bursts beyond that capacity use private direct
mappings. Normally two payload slabs per touched class may be kept warm (up to four after observed contention); higher-numbered
slabs are unmapped when their checked slot ledger becomes empty. The direct
profile (`VELC_ALLOCATOR=direct make build`, also used in the SSE2 matrix)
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

Boundary: valid C ownership, including that a freed pointer is an exact
current slot and the caller is not concurrently freeing/copying it; trusted
mapping provenance, kernel zeroing, page geometry and memory ordering;
trusted atomic lock admission and raw ptr/FFI/header glue. Thread scheduling,
liveness/fairness and fork-safe recovery are not proven. Mapping unaffiliated
objects and arbitrary double/invalid free are not promised. These invariants
prove slot ownership bookkeeping conditional on the boundary, not whole ABI
or lifetime of every C object. Free performs range checking but is not an
invalid-pointer sanitizer.

The checked resize transaction models liveness, nominal size and a sequence
of possibly uninitialized bytes. Failed growth cannot retire or mutate the
original in that model. Moving growth copies the exact preserved prefix
before retiring the old block. The executable negative test lowers only a
child's address-space limit to produce a real allocation failure and checks
the old live extent and contents. Mapping, acquisition of a disjoint buffer,
physical copy and release are explicit trusted adapters. A deliberate
early-retirement mutation must not emit an object.

The default allocator uses up to 32 slabs per size class before falling back
to direct mapping. Additional descriptors are published once and stay mapped;
two warm slabs per class are normally retained, up to four on a contended class. Other payload mappings are returned
only when the checked slot-set transition establishes that no slot is live.
The header points at the actual stable owner even when a different thread
frees the block. Direct mappings and alignment behaviour are unchanged.
Verification does not cover the kernel, atomic publication or client lifetime
contracts. A full fork-safety guarantee is not claimed. The bounded number of
class descriptors trades a small amount of process-lifetime metadata for stable
ownership and less mmap/munmap work during bursts.

## Ordinary fork

After user prepare callbacks and before the kernel fork, velc freezes new
descriptor publication, then locks each existing pool in a fixed order. Both
return paths unlock the stable owner list in the reverse order before running
user callbacks. Allocation/free normally owns at most one class; the publication
path does not acquire a class while publishing. Direct mappings have no pool
locks. The coordinate function proves the complete 9×32 walk and its inverse;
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
keep the original last-live-slot reclamation; the per-class limit stays 32.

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

The verified class size, wrap, and forward/reverse fork indices cover the 480
possible banks. Native mapping, atomics and validity of caller-provided
pointers are still trust boundaries. The small-surge test holds 320,020
initialized simultaneous objects in a child process with a 128 MiB virtual
memory limit and exercises ordinary fork. This is not an exhaustion-free
allocator; larger or differently distributed workloads can still fall back.
