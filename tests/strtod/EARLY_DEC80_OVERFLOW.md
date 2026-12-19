# Early binary80 decimal overflow under reduced x87 precision

This changes only the default musl-compatible path for an ordinary nonzero
decimal token with adjusted decimal position greater than 8222, at most
320 retained significant digits, no clipped-digit sticky bit, and no
more than 4096 consumed units. On the pinned Linux x86-64 ABI the cutoff is
floor((64 - LDBL_MIN_EXP) / 2). The scanner is unchanged; this uses its
existing adjusted position. Even when the existing positive exponent
scanner saturates at its large bound, the bounded token cannot bring that
exponent anywhere near this cutoff through point placement. Zero tokens,
hex, below-cutoff overflow, gradual subnormal/underflow, PC64, and
the alternate exact-IEEE policy retain their old path.

Previously the reduced-PC software far path emitted an all-64-bit
maximum finite value for the directed-saturation arm. For the admitted
case, the pinned code sets ERANGE and executes (sign * LDBL_MAX) *
LDBL_MAX with two x87 multiplies. The new hardware adapter preserves this
operation order, publishes ERANGE before arithmetic, and reads rather
than changes the caller's x87 control mode. Only the actual x87
operations raise the exception flags; there is no software reconstruction
of the flags or rounded result. The private routine is local and hidden.
The IEEE object omits the default-policy private routine entirely.

Verus covers execution of the live threshold, source-extent/positivity
admission, and exact integer-sign/ten-byte max-finite image used by the
adapter. Relaxing the strict threshold by one causes the new contract to
fail. The parser statement as a whole, calling convention, hardware
arithmetic/exception delivery, and raw C inputs are trust boundaries; no
claim about asynchronous trap handlers or universal numerical parity.

Run tests/strtod/early-dec80-overflow.sh with the built release core and,
optionally, the frozen prior core. Both independently seeded test runs
compare the same C object in musl and velc static binaries plus one
unchanged PIE run by both loaders. They check both C and C.UTF-8,
strtold/wcstold and width-bounded sscanf/swscanf, end/count, errno, result
bits, public fenv, both x87 and SSE sticky exception banks and retained
control state. Near-cutoff, near-overflow, excessive digit/extent,
zero, hex and underflow controls are excluded from parity but are
exactly compared to the prior results when the prior core is supplied.
