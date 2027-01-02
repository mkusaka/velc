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

Native x86-64 size, LAND 128 baseline 53241748513 and trial 53245688491:
`fscanf` −600/−592, `sscanf` −600/−608, `strtod` and `wcstod`
−592/−584 each, `strtold` −664/−656 file-backed bytes (default/alternate).
The read-only reduction covers up to 64 bytes of new code and 16 bytes
of unwind in each link; initialized writable data and BSS are unchanged.
The isolated const evaluation accepts the original index and rejects a
wrong product index at the equality assertion. In-memory source mapping
kept all 3,314 verdict classes and assumption lists; 43 explanatory rows
changed. These are not timing or native proof receipts.
