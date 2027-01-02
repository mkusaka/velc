# 0263: Keep x86-64 decimal multiplier words together

**2027-01-02 · Trial not adopted**

Keep normalized multipliers, unlike the [power reconstruction
trial](0262-pack-x86-fine-decimal-powers.md). Share the zero low word
of the first 28 fine factors; split the coarse shifts from the padded
four-word records. No per-value product or normalization is added.
The isolated const checks reject corrupt fine words and coarse shifts;
the independent lookup comparison matches all original entries and
rejects a wrong index at fine factor 27.

Native x86-64 baseline 53241748513 and trial 53248317583 show file-backed
savings of 200/192 B for `fscanf`, 200/208 B for `sscanf`, 176/168 B
for `strtod` and `wcstod`, and 296/288 B for `strtold` (default/alternate).
The largest executable growth was 112 B; unwind grew 16 B. Initialized
data and BSS were unchanged. All selected witnesses ran.

The native paired x86-64 run 53248356956 found four losses beyond both
gates. With an extra thread, default FILE ordinary decimal lost
5.56%/+6.65 ns and alternate FILE suppression lost 5.50%/+17.29 ns.
Alternate long `strtold` lost 5.47%/+18.78 ns with one thread and
5.49%/+18.90 ns with two, outside the identical-binary A/A middle half.
Differential and shipped corpus checks passed. Keep the tables rather
than retain a loss in either layout. No AArch64 speed or bounded
qualification is claimed, and no runtime or assumption change ships.

The 3,314 source-attributed verdict classes and assumption lists were
unchanged; 43 explanatory rows counted the additional ordinary lookup.
