# 0261: Keep printf decimal limb conversion inline

**2027-01-02 · Trial not adopted**

Use one out-of-line copy of `limb_text` for the FILE fragments and
batched buffer output. Keep its nine-digit contract, rounding and
sink state.

On x86-64, the witness links from 53254039569 were compared with
53241748513. `printf` and `snprintf` each grew 120 allocated
file-backed bytes in both layouts: 160 more executable bytes and
40 fewer unwind bytes. `fscanf` section sizes were unchanged.
The scoped regex repair between those snapshots was byte-identical
on x86-64. The selected witnesses ran with both providers.

Do not adopt a larger linked body. No proof, AArch64 size or speed
qualification is claimed, and no runtime change ships from this trial.
Prioritize removing a complete formatter execution path instead.
