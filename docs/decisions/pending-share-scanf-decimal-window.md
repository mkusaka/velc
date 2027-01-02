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
