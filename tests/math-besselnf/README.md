# Native float general-order Bessel
The pinned SunSoft musl v1.2.6 recurrence is binary32 (no scalar
binary64 arithmetic in this owner slice); owned j1f/y1f can themselves
use their existing pinned mixed-width phase path. There is no
forwarding to binary64 jn/yn or host libm. Actual order normalization
uses the verified |n|-1 helper, including INT_MIN. Float has no
large-argument quadrant shortcut. Verus checks the live parity mask
and tiny Taylor degree clamp (at most nine factors); both mutations
are rejected before object emission. Floating recurrences, numerical
error, termination, fenv and ABI are not mechanically proved.

480,000 raw rows per static/identical-PIE reference/candidate route.
Usual orders are bounded at magnitude 256; INT_MIN/INT_MAX are used
only for zero and nonfinite early routes. The native fixture has a
timeout and masks FP traps. Untouched stock produces three jnf and
two ynf numerical diagnostics, identical on all four routes with rc0.

Independent mpmath 1.3.0 at 170 decimals tested 756 finite-result
samples, |n|<=16 and 2^-10<=|x|<=65536 within each real domain.
Sample maxima of |error|/max(1, |ideal|) were 2.26e-7 (jnf)
and 9.15e-7 (ynf). Pole/near-root diagnostics remain separate
from pinned bitwise compatibility and no global error bound is claimed.
