# Workspace binary80 decimal overflow with reduced x87 precision

The pinned x86-64 musl decimal scanner normalizes finite input, forms the
three positive radix cells, then applies the sign and residual fraction.
It may halve the rounded significand and increment the scale before
scalbnl. The admitted workspace-overflow route uses the existing shared
workspace coefficient/cell splitter and native stage already used by
the internal normal converter. It does not substitute the separate early
overflow multiply, force another control word, or synthesize exceptions.

The live admission requires default musl policy, all x87 exceptions masked,
PC24/53, adjusted decimal position 4933–4934, binary exponent 16385–16390,
normalized nonzero coefficient, no clipped-digit sticky bit, at most 320
retained digits, and at most 4096 consumed units. A lower admitted scale
of 16322 is already above the native stage's 16320 ERANGE test, even
before a possible carry increases the scale. The executable admission,
normal operand image, exact radix recomposition and scale bound are
checked by the verifier; decreasing the lower exponent by one or admitting an x87
control word with invalid exceptions unmasked are rejected mutations. This does not prove underlying full decimal workspace
refinement, libc-wide numerical compatibility or assembly/hardware
semantics. Unmasked modes retain the prior path; no promise about delivery
of hardware traps or asynchronous observation of errno.

Near overflow at binary exponent 16384 and below, larger adjusted decimal
positions outside the workspace (including 1e4934), subnormal, hex, sticky
or long tokens and the pre-existing early-overflow branch all keep the
prior implementation. Explicit IEEE build remains byte-identical and
PC64 results are locked to the prior in the native tests.

Run `tests/strtod/normal-dec80-overflow.sh NATIVE_CORE [PRIOR_CORE]` with the
pinned local tools. The old scope and PC-mask mutations targeted the retired
stage, not the shared ring.
The same C object drives static musl/velc and a single PIE via both
interpreters. It compares result bytes, count/end, errno, fenv and the
x87/SSE status banks across locales C and C.UTF-8, all valid PC/RC modes,
strtold/wcstold and width-bounded sscanf/swscanf. The additional run with
only the x87 invalid exception unmasked uses normal finite inputs that
do not raise invalid and preserves prior behavior. When supplied, the
prior core locks all excluded rows byte-for-byte. Raw matrices are
streamed to gzip files in the temporary test directory.
