# Try packing the normalized x86-64 decimal tables

**2027-01-02 · Trial in progress**

Keep the exact normalized words in memory, unlike the [reconstructed
power trial](pending-pack-x86-fine-decimal-powers.md). The first 28 fine
factors all have a zero low word; share that zero. Keep a separate array
of coarse shifts rather than padding each four-word multiplier. There
is no added multiply or normalization in the value path. Constant
assertions check the original words and exact shift conversion.

Measure linked rather than raw table savings: bounds and indexing may
add code, and the separated loads can affect both layout and speed.
Keep the AArch64 table representation and all rounding policies.
