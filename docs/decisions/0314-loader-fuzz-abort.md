# 0314: The loader fuzzer reported a damaged object's own death as velc's

**2027-01-03 · Adopted**

Fuzz run 53292912082 (x86-64, target loader) had 16 findings "velc dies (signal 6)
on an excluded input", each only behind the inputs before it.

## Cause

The harness, not velc. Signal 6 is the `abort()` of `targets/loader.c`, which
reports a child that died in libc.so. The child died by SIGSEGV at pc 0.

The files of the three saved findings, decoded, make `DT_GNU_HASH` of `both.so`
a `DT_INIT` of 0x298 and let the first segment run. velc calls that constructor,
as musl does. By the bytes (not by a trace of these files) the zero fill there
runs into the PLT, whose first entry jumps through a word of the GOT that is 0
with `-z now`. Run 53310509658 reproduced the death (54 findings; pc 0 with 0 on
top of the stack in the one logged). pc 0 was not excused as outside of libc.so. What such code does
depends on registers at the call, which is the likely reason why the saved
inputs did not die again when replayed.

The same flaw has a second form: a `DT_INIT` at `answer` of the object calls
`strlen` with whatever the register holds, and dies inside of libc.so (9 to
13 findings in each 2 million executions of run 53338605886, which started from
such an input).

## Choice

The good files have no code that runs at load time, so any such code is the
damage, and after it the process can die anywhere. For a death that would be
reported the worker does the load again in a traced child, one instruction at a
time, and drops the death if the child runs an instruction outside of libc.so,
the worker and the vDSO. A loader that dies before it gets there is reported.

Blind: a loader error that shows only after the code of a damaged object ran, and
a wrong jump of the loader itself to an address outside of libc.so, because that
looks the same. Only 3 of the 16 findings had saved files to decode; the cause of
the others is taken to be the same.

Rejected: excusing every pc 0 (blind to a null call of the loader); reading the
word at the top of the stack (blind to a jump to 0, no help for `strlen`);
tracing back only who jumped to 0 (left the `strlen` deaths, and needed the
counts of the coverage hooks rewound to die the same way twice).

## Check

The last line of `tests/fuzz/regress/loader.txt` is a `DT_INIT` at the first PLT
entry. It is reported without the repair and excused with it. A loader changed to
call address 0 in `dlopen` is still reported (run
53342444290). In that run 4 searches of 900 s, started from both forms, made 7.3
million executions with no finding.
