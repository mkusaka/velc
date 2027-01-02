# Try compact x86-64 exact decimal powers

**2027-01-02 · Trial in progress**

Store the first 28 exact powers of five in 64-bit words. On x86-64 the
remaining powers are a 64-by-64 product with `5^27`; apply the original
normalization shift at the call site. The ratio check needs the odd
factor itself. Keep the AArch64 table representation unchanged.

Constant assertions match all 55 reconstructed powers against the
original normalized words and shifts. No rounding, range or exception
policy changes. Measure the floating scanners and direct text converters
because negative scales often use the reconstructed half of the table.
The additional multiply and normalization are not assumed to be cold.
