# Differential fuzzing with coverage

Each target of `targets/` reads bytes that the search makes and calls one part of
the C library that reads foreign input. The same object is linked with velc and
with musl 1.2.6, and two processes run each input. Compared are results, errno,
end pointers and every byte of the output, inside and behind what was written.
Inputs and outputs end at a page without access, and in a second run they start
behind one. An input that takes more than `--limit` milliseconds of processor
time in velc and not in musl is a finding, as is the death of either process.

The units of velc under test are compiled a second time from the same source and
cfg, with the coverage passes of the pinned rustc. `replay --shipped` uses the
archive as it is built for release and nothing else.

    run.py check                                    lists only, no compiler
    run.py replay --shipped --musl DIR --velc DIR --work DIR [TARGET...]
    run.py fuzz --seconds 20 --save --musl DIR --velc DIR --verus DIR --work DIR [TARGET...]
    run.py table --limit 9000 ...                   docs/porting/checks/fuzz.tsv

On x86-64 `x86.sh` gives the directories. Do not run two commands at once with the
same `--work`, nor two `table` at all.

| file | what |
|---|---|
| `corpus/TARGET.txt` | inputs that reach something new, one per line, with `\xNN` for other bytes; the search shrinks and replaces them |
| `regress/TARGET.txt` | inputs of errors that were found and mended; they stay |
| `exclusions.tsv` | every predicate that takes an input out of the comparison, the place in musl and the reason |

`uncompared` still runs velc, which must not die; `undefined` runs neither.
`endless` runs and compares both, but it is no finding if musl does not end and velc does.
musl gets a tenth of the limit there. With `instead` musl runs another input that must have the same
answer, because it is wrong on this one, so velc is judged there too.
A class of inputs gets a predicate only for an error or undefined behaviour in
musl that somebody has read there, or for a difference that docs/aarch64.md names,
never because the results differ.

`loader` runs on x86-64 only. velc checks a mapped file there. On AArch64 it trusts
one, as musl does. A damaged object can name its own code to run at load time,
which may then die anywhere, also in libc.so: a death is no error if the worker,
doing the load again one instruction at a time, gets into that code.

`ci.yml` only replays the saved inputs, so a commit has the same result each time. `fuzz.yml`
searches for new ones for hours, once a week or by hand, with another seed in each run. Its artifacts have `TARGET-findings.txt` and
`TARGET-corpus.txt`; to take a corpus over, copy it to `corpus/`.

Not reached by any target: `dn_comp`, and the bodies of functions that are missing in
`docs/porting/checks/fuzz.tsv`. A row there says that some region of the function ran, not that it is right.
