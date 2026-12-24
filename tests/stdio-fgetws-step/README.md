# Native fgetws bounded destination step

In the real FILE read path, the verified numeric bound reserves the
last slot in a positive `n` for the NUL. For each accepted loop step,
the current index is less than the reserved index and the next index
is exactly one greater, no further than the reserved index. The raw
loop only uses the successor after a successfully decoded wide unit.
It starts at zero and emits its existing NUL at the final index.
This is verification of the executable integer projections, not the
raw FILE loop, decoder, destination ownership, or memory writes.

The local fixture uses C and C.UTF-8, capacities 0 through
10, destinations ending at an inaccessible page, synthetic memory
streams, and byte-oriented stream controls. It records return status,
output/terminator, errno, orientation, error and EOF, and file
position. Run with the pinned toolchain:

    bash tests/stdio-fgetws-step/check.sh COMPILED_TARGET
    bash tests/stdio-fgetws-step/negative.sh

The gate links the same C object with musl and compares all 924
records byte for byte. Negative capacities are undefined, and musl
writes in front of the buffer; velc rejects them with `EINVAL`, which
a second run checks alone. The negative
compiles a still-bounded no-increment mutant and requires rejection
at the exact step postcondition, without an emitted object.
