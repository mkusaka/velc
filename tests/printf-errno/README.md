Sequential narrow printf %m uses the same native strerror lookup as
the existing positional formatter. No value argument is consumed;
dynamic width/precision arguments still follow the ordinary grammar.
The helper deciding whether the errno route applies is shared and
checked by Verus; actual C argument association and strerror storage
remain trusted. Invalid length modifiers do not gain new acceptance.

The exact same object executes pinned musl static, velc static and
owned PIE. Both C and C.UTF-8 compare eight errno inputs (including
unknown negative/positive and zero), mixed numeric/literal/variadic
formatting, dynamic width/precision, n=0/truncated buffers and an owned
stream. Successful calls preserve errno in these cases; real output
failure on an owned full nonblocking pipe reports EAGAIN instead and
invalid length reports EINVAL. Existing unrelated stream restrictions
or all possible formatting semantics are not claimed.
