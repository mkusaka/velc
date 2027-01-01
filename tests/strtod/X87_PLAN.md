# Compact decimal x87 input image and precision boundary

> Historical for the default policy: since [record 0173](../../docs/decisions/0173-musl-floating-ring.md)
> default decimal text goes through the shared ring, and the compatibility
> stages described here are not reached. "Actual", "live" and "default" below
> mean the code before that record. The fixtures still compare the shipped
> result with musl.

The actual compact decimal branch now constructs its x87 operand image
with a checked, independently usable Rust constructor. A 64-bit
normalized integer quotient is the exact bulk significand. The
fraction is signed zero, the bias positive zero, and the signed tail
is exactly zero, one quarter, one half or three quarters according to
the proved residue cell. Compact exponents put the scaling argument
in [-1328,1201] and require no subnormal chopping. Compile-time
assertions pin the actual 16-byte operand containers and the offsets
read as 10-byte images by the existing assembly. The x87 rounding,
hardware control/status effects and final scaling are not proved.

The native matrix includes signed neighbors around 2 - 2^-64 (the
halfway that can carry into the next exponent), exact controls,
all four rounding directions, an existing exception flag and each
of the three valid precision-control settings. It verifies the
control word does not change and the preset flag is retained.

Historically, of 160 records per setting, the direct quotient image
agreed with pinned musl in 48 PC=24, 114 PC=53, and all PC=64 cells.
The reduced-PC compact path now uses the typed integral shortcuts and
positive radix recurrence documented in REDUCED_PC.md. This fixture
requires all 480 records to agree. To retain the raw outputs:

    VELC_X87_TEST_OUT=/tmp/velc-x87 VELC_X87_REQUIRE_ALL_PC=1 bash tests/strtod/x87-plan-check.sh target/velc

Encoding a half residue as three quarters in the actual prior stage
passed 199 proofs and changed four default-PC native outputs. The
new image theorem rejects the equivalent mutation. The existing
compact exponent and width gates pass alongside this scoped gate.
