# 0260: Keep the seven-digit scanf exponent emitter

**2027-01-02 · Trial not adopted**

Try a backward decimal digit loop in `scale_text` instead of spelling out
seven divisions. Keep the sign, zero padding and magnitude contract; the
caller would still append the same suffix to the input token. An independent
model agreed for all 1,000,001 magnitudes.

On native x86-64 LAND 128 (baseline 53241748513, trial 53242821468) `fscanf`
lost 48 executable bytes but `sscanf` gained 16 in each layout. No other
allocated section changed, and `strtod`, `strtold` and `wcstod` kept their
section sizes. All selected callers ran under both providers in both layouts.

Do not trade a larger string scanner for a 48-byte FILE saving. This is a
size refusal. The initial Verus run 53242806877 did not establish that the
seven-digit exit leaves no quotient. The follow-up proof refinement did not
change the executable loop or its contract. No speed or Arm qualification
is needed to exclude this trial; neither is claimed. No code, assumption or
mutant change ships. Revisit only if the digit emitter and its use can both
shrink without a performance loss.
