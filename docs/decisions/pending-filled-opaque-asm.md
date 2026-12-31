# Record the opaque buffer premise

`caller::filled` is shared by the resolver, mount-entry parser, gettext
catalogues and random-state code. It accepts exclusive writable bytes and
returns a mutable byte slice after an opaque assembly block. Record its
memory premise as I30, separately from I1's caller loan. The compiler must
allow an assembly write through the supplied pointer; permission to write
does not establish that the bytes have values afterwards.

Miri refused the original inline assembly as unsupported. An extracted
one-byte fixture with a no-op in its place was rejected by recursive
validation when constructing the slice. That substitute does not preserve
the opaque memory effect, so it is not evidence of a defect in the shipped
body. On the resolver path, musl 1.2.6 passes writable memory to `recvmsg`
and tests its returned length before reading the response. No native output
difference was observed. Leave the assembly, ABI and proof pins unchanged.

Replay the documentation check with `git diff --check` and `python3
verification/boundary.py --changes`; the five annotation rows keep their
keys, digests and verdict classes. There is no new CI job or Kani claim.
