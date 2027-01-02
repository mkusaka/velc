# Try sharing the scanf decimal window reader

**2027-01-02 · Trial in progress**

The leading decimal fast path and the ordinary directive loop each
inline `Item::decimal_field`. Try one body per input source. Keep the
existing width and cursor contracts, signs, overflow fallback, and all
three wrong versions. This is not the earlier `Reader::read` refill
trial: it does not change the refill path or the integer accumulator.

Measure allocated file-backed bytes in both layouts before qualifying
speed. If the body saves enough, pair short leading fields and later
width-limited fields as well as the general scanner controls. No new
trust, ABI change or parser policy is intended.

X86-64 attribution 53332555199 saved 72/83 B in `fscanf` and 352/348 B
in `sscanf` (default/alternate). Both verification runs passed
(53332586934 and 53332594119); all 3,314 proof-map rows are identical.
The native pair now adds first decimal and later width-limited decimal
cases for both sources, retaining the floating-input timing controls.
It also runs the exact x86-64 `sscanf` matrix and FILE scan fixtures.
