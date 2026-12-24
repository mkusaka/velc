# Native fgetws destination bound

`wide_line_last` reserves the last slot of a positive `n` for the NUL.
Only that projection is proved, not the raw FILE loop, the decoder,
destination ownership, or memory writes.

The local fixture uses C and C.UTF-8, capacities 0 through
10, destinations ending at an inaccessible page, synthetic memory
streams, and byte-oriented stream controls. It records return status,
output/terminator, errno, orientation, error and EOF, and file
position. Run with the pinned toolchain:

    bash tests/stdio-fgetws-step/check.sh COMPILED_TARGET

The gate links the same C object with musl and compares all 924
records byte for byte. Negative capacities are undefined, and musl
writes in front of the buffer; velc rejects them with `EINVAL`, which
a second run checks alone.
`verification/mutants.py` rejects a bound without the reserved slot.
