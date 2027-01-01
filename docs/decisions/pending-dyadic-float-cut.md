# Use a direct cut for a denominator of one

**State:** trial on x86-64, pending native evidence.

The general binary32/64 converter used its decimal division workspace
for hexadecimal coefficients, although the denominator is one. An
expanded native pair measured hexadecimal `strtod` at 5.18 times musl
1.2.6 (53121996337). Computing the exact cut from the leading exponent,
two adjacent words and the existing checked half/sticky test avoids
building and dividing large integers on this path. Rounding, exception,
errno, and lexical policy still run in the common converter. The staged
binary80 policy is not changed in this trial.

The two-word extraction is checked and has a control dropping the high
limb. A separate exact-integer check covered 99,600 format, coefficient
width and subnormal-cut settings. This is not a whole-entry proof.
Accept only on native result/flag parity, size and speed evidence.
