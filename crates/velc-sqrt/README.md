# Binary square root (x86-64 SSE2)
Signed-zero and positive-infinity fast paths are checked against exact
binary32 and binary64 bit predicates. Other inputs use actual scalar SSE2
square root with the caller's floating environment. Hardware rounding,
flags and ABI are trust boundaries. The paired differential covers
161,600 masked-exception calls including directed rounding, sticky bits,
quiet/signaling NaNs and DAZ/FTZ. No long double or unmasked-trap claim.
