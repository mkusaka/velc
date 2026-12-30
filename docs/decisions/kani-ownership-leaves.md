# Check observable ownership leaves without treating ghost rights as values

Use Kani on the shipped leaf bodies with real allocated objects and the
same projection check as the base suite. Existing property tests remain
independent. This is a separate Actions sweep, not new proof-map credit.

| Function | Inputs within the fixture | Checked projection |
|---|---|---|
| search `Test::matches` | 1–4 initialized byte elements, every index, arbitrary byte key, fixed steady byte comparator | Match equals byte equality |
| search `Test::store` | Initialized four-byte array, width 0–4, every fitting occupied prefix with room for one more, symbolic key window in a disjoint or the same four-byte array | Base address, width, copy from the old key and value frame |
| search `field` | One aligned uninitialized `Hdata` | Address of the first field; no read of the uninitialized object |
| search `kept` | One initialized `Hdata`, null table and arbitrary other fields | Address of the first field only |
| search `key` | Concrete lengths 1–4 with symbolic nonzero prefix and final zero, every index | Length and bytes reconstructed from the actual key |
| AVL `Order::compare` | Every pair of i32 keys under one total signed order; second key in a live one-node tree | Positive and zero test of comparison |
| alloc `memory::copy`, `zero` | Initialized four-byte arrays, every source/destination window of length 0–4; disjoint allocations for copy | In-window byte values, not ownership or provenance |
| lock `Locked::open`, `open_alone` | One thread, every even u8 as an instance of `Rule::good`; acquired fresh key or uncontended unkeyed loan | Returned state is even, not the interleaving or ghost rules |

The loops in the byte and search copy fixtures have unwind limit 6; the
other fixtures need no explicit limit. Controls invert equality, shorten
copies, return an address of the second field, skip a nonzero first key
byte, swap comparator operands, write a nonzero zero-fill byte, or corrupt
the even state before lending it. Each must fail its own named ensures.

The checks do not credit C callback obligations beyond the concrete models,
permission creation, reported machine ordering, kernel actions, or overlapping
ownership. Keep these cases in the manual `owners` suite pending cost and
native receipts. The clause comparison was checked locally.
