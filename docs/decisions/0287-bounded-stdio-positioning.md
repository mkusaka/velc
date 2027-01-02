# 0287: Native stdio position adapters

**2027-01-02 · Adopted**

Compare the Linux LP64 entries with musl 1.2.6
`src/stdio/{fseek,ftell,fgetpos,fsetpos}.c`. Use the shipped entry until
the same seek or tell delegate. Check the actual FILE argument and every
operand, the incoming and delegated errno, and the caller frame before
and after an arbitrary delegate FILE update. The underlying seek and
buffer behavior is not part of these one-call adapter checks.

`fgetpos` permits untouched output and writes the first word only on
success. Its musl prototype has `restrict`. `fsetpos` reads the position
before calling the delegate, including when the input is in the FILE's
backing storage. Include the other live FILE-frame harnesses in focus.
Wrong bodies cover seek origin, position word selection, signed tell
result and a write on tell failure.

Trial 53284953199 stopped on an ambiguous buffer pointer cast and a
missing unsafe block for an owned FILE buffer view. These are compile
failures, not refusals. Do not promote the names until both targets pass
the exact checks.
The C ABI, valid caller storage and native checker assumptions in
`docs/assumptions.md` apply. No new runtime code or trust.
