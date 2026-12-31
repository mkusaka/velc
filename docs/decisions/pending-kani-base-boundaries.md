# Check the base heap forwarding and mapped-byte load

The C allocator and kernel mapping are trust boundaries. Run the four
Rust bodies with default memory checks and `uninit-checks`, without
crediting ghost ownership or allocator and kernel guarantees. The
allocator stubs use two separate aligned live slots, not native heap
allocation, free or reallocation. They record the actual call.

| Body | Exact fixture | Check and wrong version |
|---|---|---|
| `heap::obtain::<u8>` | Requests 1–8 bytes, null or an eight-byte slot aligned to 16 | Size forwarding, result address, alignment and non-wrapping end; offset a non-null return by one |
| `heap::resize::<u8>` | Old prefix length 0–4, null for length zero, every initialized old byte; new size 1–8 and at least the prefix length. Model returns null or copies the prefix to a different aligned eight-byte slot | Pointer and size forwarding, failure preserves old bytes, success has the modeled address/alignment/bound and pre-call prefix; offset a non-null result by one |
| `heap::release::<u8>` | One initialized eight-byte aligned slot, every byte symbolic | Sends the address once to the free model; omit the forwarding call |
| `vdso::load` | Initialized four-byte array at its exposed address, image length 1–4, every in-image index | Returns the pre-call byte and leaves the array unchanged; flip the result's low bit |

`resize` sets unwind 9. The rest have no explicit unwind limit. The
`release` and `load` rows lack Verus ensures; their assertions are
labeled effects. `resize` does not test in-place growth, uninitialized
prefixes, the unused tail, provenance or the lifetime of an old block
after native realloc. A modeled slot says nothing about interposition,
real thread lifetimes or how the kernel maps a vDSO.

Trial 52869033721 passed both mapped-byte checks but could not instrument
an optional call record with different padding in its variants. Use a
plain pointer/size record initialized to an out-of-domain sentinel.
No memory check or required comparison is dropped.

The fixtures have no unbounded loop to abstract: actual C calls are
modeled at the existing boundary, not replaced with unproved contracts
on the Rust bodies. Replay `python3 verification/bounded/trusted/check.py
--suite base-boundaries` with pinned Kani and vstd arguments, or dispatch
that sweep. The ordinary push core gate is unchanged.
