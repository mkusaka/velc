# Run bounded Kani checks on the native target they cover

**2027-01-01 · Adopted in stages**

The bounded suite used to run only on AArch64 by repository choice, not
because pinned Kani 0.69.0 lacked x86-64 support. The trusted-leaf workflow
already used that release on both targets. Keep the existing AArch64 suite
and admit x86-64 harnesses only for the implementation they execute.
[`bounded.py`](../../verification/bounded.py) drives both selection and
proof-map attribution. The latter grants only result credit, within the
harness domain. The x86-64 oracle takes native syscall numbers and ABI
rules from musl 1.2.6, not from the implementation under check.

The first x86-64 trial ran 35 harnesses and 33 existing controls in 9m00s
(run 53194797981). Adding missing controls took 10m03s (53195391751).
The older runner accepted a pointer-bounds check as the refusal for a
buffer allocation mutant. That is not the requested result assertion:
check capacity on allocation failure before using it as a pointer bound.
The native gate requires a harness assertion, not just a failing solver run.
A separate x86-64 run checked nine shared syscall harnesses and nine
wrong versions in 55 seconds (53196250237). The expanded syscall trial
checked 13 harnesses and 15 wrong versions in 80 seconds (53197459977),
including the buffer capacity refusal. The first x86-64 assembly and object
comparison runs stopped at formatting, before building (53197549442,
53197542587). After formatting, the x86-64 objects were byte-identical
(53198021950). Assembly checking then stopped at the old digest of the
unchanged mq cancellation premise (53198027705); the digest now covers the
function with its isolated instruction leaf. The x86-64 assembly check
then passed (53198391509). The shared x86-64 suite took 11m18s for 56
harnesses and 64 refused controls (53197690346). It adds 121 complete
x86-64 result verdicts; all AArch64 proof-map rows are unchanged.

The ABI slice uses the x86-64 old event, descriptor and time syscall
routes, not the Arm routes. The first `utimensat` trial hit CBMC's `memcmp`
unwind while comparing timevals (53201347723); compare all four words
individually at the same bound. Assembly checking refused the inotify
fixture annotation's stale digest after isolating the instruction
(53200670792, 53200678920). Its scope remains test builds only.
The scalar timeval check and its wrong version passed their gate (53202048873).
The gate self-test now models three existing x86-64 musl agreements instead
of expecting every synthetic musl case to fail on both targets.

Model only the existing instruction and uncancelled-thread boundaries;
removing assembly from the Kani build does not establish anything about
instruction encoding or kernel behavior. `quad` checks Arm binary128,
not the binary80 or assembly paths on x86-64. More expensive harnesses
remain on demand when they would turn the bounded job into the longest
check. A native harness and an assertion-level refusal are needed before
adding a target to the list. The full inventory adds 217 complete and 48
limited x86-64 results, with no AArch64 verdict changes. The nine native
fallback or status checks with a narrower range stay limited. The full
x86-64 suite verified 90 harnesses and reached all 102 intended assertions
in 10m22s (53202056042), shorter than the AArch64 bounded gate; no split is
needed. The affected objects were byte-identical on both CPUs
(53202174812, 53202777162), and both assembly gates passed
(53202071720, 53202063938).
