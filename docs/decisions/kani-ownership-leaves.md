# Check observable ownership leaves without treating ghost rights as values

Use Kani on the shipped leaf bodies with real allocated objects and the
same projection check as the base suite. Existing property tests remain
independent. This is a separate Actions sweep, not new proof-map credit.

| Function | Inputs within the fixture | Checked projection |
|---|---|---|
| search `Test::matches` (probe) | 1–4 initialized byte elements, every index, arbitrary byte key, fixed steady byte comparator | Intended match equals byte equality; test only |
| search `Test::store` | Initialized four-byte array, width 0–4, room `4/width` and every prefix shorter than that; width zero instead uses room 4 and `used=0..3`. Symbolic key window in a disjoint or the same four-byte array | Base address, width, copy from the old key and value frame |
| search `field` | One aligned uninitialized `Hdata` | Address of the first field; no read of the uninitialized object |
| search `kept` | One initialized `Hdata`, null table and arbitrary other fields | Address of the first field only |
| search `key` | Concrete lengths 1–4 with symbolic nonzero prefix and final zero, every index | Length and bytes reconstructed from the actual key |
| AVL `Order::compare` (probe) | Every pair of i32 keys under one total signed order; second key in a live one-node tree | Intended positive and zero test; test only |
| alloc `memory::copy`, `zero` | Initialized four-byte arrays, every source/destination window of length 0–4; disjoint allocations for copy | In-window byte values, not ownership or provenance |
| lock `Locked::open`, `open_alone` | One thread, every even u8 as an instance of `Rule::good`; acquired fresh key or uncontended unkeyed loan | Returned state is even, not the interleaving or ghost rules |

`Test::store`, `key`, and alloc `copy` and `zero` use unwind 6; others set no
explicit limit. Passing-suite controls shorten copies, return the second
field's address, skip a nonzero key byte, write a nonzero fill byte, or
corrupt the even state. Each fails its own named ensures. The unsupported
callback probes retain their inverted comparison and swapped-operand
controls but neither produces a Kani result.

The checks do not credit C callback obligations beyond the concrete models,
permission creation, reported machine ordering, kernel actions, or overlapping
ownership. Run 52855176749 passed eight Kani body checks and their controls
on both targets. `Test::matches` and `Order::compare` hit Kani 0.69's
unsupported initialization checks for function-pointer calls on both CPUs.
Keep `-Z uninit-checks`; retain these as `--suite callback-probes` to
reproduce the limitation. For the real indirect calls use the existing
`search/array_elements` and `avl/caller_order` tests, not Kani credit.
Run 52856678615 passed the eight supported pairs in 55 s on AArch64 and
38 s on x86-64. Revisit if Kani adds indirect-call initialization checks.
