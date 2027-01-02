# 0238: Keep the x86 narrow numeric fallback in its current body

**2027-01-02 · Trial, not adopted**

Try separating `float_parse::numeric`'s integer ratio fallback from its
zero check and compact normal attempt. Leave the exact same ratio,
rounding and flag operations in a non-inlined callee. Pass the existing
sign and minimum subnormal exponent; no contract is changed.

Native LAND 127 run `53230972282` compared both static layouts with
byte-identical A/A and pinned musl. Each `fscanf`, `sscanf` and `strtod`
link grew 96 bytes. Scanner growth was 16 executable and 80 unwind bytes,
with initialized writable data and BSS unchanged. `strtold` had no size
change. Alternate FILE `%*f%n` also lost 6.49% in the paired median and
more than 1 ns, outside the A/A middle half.

Keep the shared original body. Revisit if a split avoids the extra
call-frame cost and shows a real link-size gain without slowing the
ratio or compact inputs. No source or build-policy change ships.
