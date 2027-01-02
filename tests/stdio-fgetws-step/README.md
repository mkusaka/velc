# Native fgetws destination bound

`wide_line_last` reserves the last slot of a positive `n` for the NUL.
`widen_line_ascii` checks the width, values, and newline stop of the
buffered ASCII prefix. The raw FILE and decoder boundaries retain
their existing contracts.

The local fixture uses C and C.UTF-8, capacities 0 through
10, destinations ending at an inaccessible page, synthetic memory
streams, and byte-oriented stream controls. It records return status,
output/terminator, errno, orientation, error and EOF, and file
position. Run with the pinned toolchain:

    bash tests/stdio-fgetws-step/check.sh COMPILED_TARGET

The gate compares 1,056 records byte for byte in matched static and
owned PIE runs on Linux. Negative capacities are undefined, and musl
writes in front of the buffer; Velc rejects them with `EINVAL`, which
a separate static run checks alone.
`verification/mutants.py` rejects a bound without the reserved slot.
