# 0270: Keep sequential and positional printf execution separate

**2027-01-02 · Trial not adopted**

Share the literal loop and typed conversion emission, retaining positional
preflight, ascending argument capture, and positional width/precision error
ordering. Keep the positional cache off the sequential frame. The first
compile (53260421427) rejected a borrow after moving the specification; the
revised variant read the argument first.

In the native x86-64 pair (53261332323), `printf` saved 372/376 bytes and
`snprintf` saved 368/376 allocated file-backed bytes in default/alternate
layouts. Text fell 912 bytes per root and layout, unwind fell 40, and
read-only bytes grew 536–544. The map (53261185400) replaces the 2,749-byte
positional renderer with a 695-byte cache wrapper and a 699-byte field
resolver. The new common renderer is 4,945 bytes. The pinned musl footprints
were unchanged.

Paired native x86-64 timing rejects 29 of 44 rows at the joint 5%/1 ns
threshold (42 when either loss suffices). Worst `printf` integer was
+15.55%/+6.204 ns, `snprintf` integer/string +23.83%/+10.130 ns, and mixed
`fprintf` +9.03%/+11.839 ns. All four rows in each of those cases failed
both thresholds. The saved printf corpus replay reached the timing stage.

Scoped verification passed on x86-64 (53261179948) and AArch64
(53261192047). The x86-64 positional suite (53261213580), focused wrong
versions (53261609697), and assembly checks (53261220726) passed. All
3,314 proof-map rows were unchanged; there was no new trusted body. The
AArch64 pair job 53261555125 did not qualify; no AArch64 size or speed
claim. An AArch64 assembly check was submitted independently.

Do not adopt: the frequent sequential losses outweigh a few hundred bytes
of size savings. A different approach would have to keep sequential value
selection and emission competitive without duplicating the entire formatter.
