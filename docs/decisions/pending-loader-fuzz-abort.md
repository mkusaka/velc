# The loader fuzzer reported a damaged object's own jump to 0

Fuzz run 53292912082 (x86-64, target loader) had 16 findings "velc dies (signal 6)
on an excluded input", each only behind the inputs before it.

## Cause

The harness, not velc. Signal 6 is the `abort()` of `targets/loader.c`, which
reports a child that died in libc.so. The child died by SIGSEGV at pc 0.

The dying files of all three saved findings make `DT_GNU_HASH` of `both.so` a
`DT_INIT` of 0x298, set all flags of the first segment and cut its file size.
velc calls that constructor, as musl does. By the decoded file and the bytes of
`both.so` (not by a trace of a dying process) it runs the zero fill (`add [rax],al`)
into the PLT at 0x1000, whose first entry pushes the second word of the GOT and
jumps through the third. Both are 0 with `-z now`.

So the object itself jumps to 0, which the target wanted to excuse as it does
any death outside of libc.so. pc 0 was never excused, because a loader that
calls a null pointer gets there too. The instructions of the zero fill write
where rax points at the call, so the same file can also die elsewhere: the
reason why the inputs did not die again in other processes (an inference).
Replaying the saved inputs gave no death. A fuzz run with another seed did (run
53310509658, 54 deaths; the one logged had pc 0 and 0 on top of the stack).

## Choice

`in_child` gives, for a jump to 0 on x86-64, the place it came from: the work runs
again in a traced child, one instruction at a time. A place in libc.so is still an
error; so is a death without the handler, or one that does not come back.

Rejected: excusing every pc 0 (blind to a null call of the loader), and reading
the word at the top of the stack (blind to a jump or return to 0).

## Check

The last line of `tests/fuzz/regress/loader.txt` is a `DT_INIT` at the first PLT
entry. It is reported without the repair and excused with it. A loader changed to
call address 0 in `dlopen` is still reported (run 53324121220,
which also fuzzed the target for 900 s without a finding).
