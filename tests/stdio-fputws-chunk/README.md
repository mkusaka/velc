# Verified fputws encoded-chunk endpoint

The actual staging path uses the proved endpoint for both the
destination slice and the new logical used length. It is absent
precisely when the complete encoding does not fit, otherwise it is
exactly the old used length plus the encoded byte count and within the
buffer. A positive encoding advances. This strengthens an existing
proof obligation, so the total proof count does not change. No raw
wide pointer, FILE lifetime, codec, byte copy or output transport is
proved here. The existing 1024-byte batching and final return policy
remain.

Run the 480-row same-C native static comparison with pinned musl:

    bash tests/stdio-fputws-chunk/check.sh COMPILED_TARGET
    bash tests/stdio-fputws-chunk/negative.sh

The source ends at a protected page. It generates ordinary C and
C.UTF-8 sequences across 1024- and 2048-byte boundaries, complete and
unencodable cases, and records the real byte payload in an anonymous
owned file. The compared fields include return value, logical
position, error and EOF status, and errno; none differed in this
bounded fixture. The rejection gate requires real Verus failure at
the exact endpoint postcondition and no object for a still-in-range
short endpoint.
