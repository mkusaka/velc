# 0236: Keep the 128-bit product inline in x86 decimal conversion

**2027-01-02 · Trial, not adopted**

After the [high-half outline](0235-outline-x86-decimal-high-half.md),
try sharing its smaller `scaled::wide` product instead. The value, carry
operations, format policies and Arm attributes are unchanged. This puts
calls around products even within a single-width link.

Native LAND 127 run `53229015787`, both static layouts: `strtold` saved
128 bytes per link, but `fscanf` and `sscanf` each grew 144 bytes (96
executable and 48 unwind), and `strtod` grew 384 bytes. Writable data and
BSS were unchanged. Short `strtod` lost 11.35%/11.58% in paired medians
(over 8 ns in each layout), outside A/A. The alternate FILE `%lf` median
lost 5.78%, also over 1 ns and outside A/A. Narrow exponent rows confirmed
the loss. Do not adopt this replacement or relax the timing gate.

Keep the multiply inlined. Revisit only if a smaller body or call ABI
saves bytes in the scanner without an ordinary decimal timing loss.
