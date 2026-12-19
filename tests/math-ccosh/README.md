Native C99 binary32/64 ccosh and ccos using the existing checked
raw tags, sign-only rotation, shared scaling and owned scalar kernels.
Tests compare 720,000 raw component, MXCSR and errno rows in each
of four pinned/owned native static and same-PIE runs. Existing
mask/route proof is executed by these new exports; SSE instruction
behavior, numerical approximation and complex ABI are tested only.
Independent high-precision samples show finite binary64 distance
up to 3 encodings and nonfinite disagreement counts 1/5. Binary32
has 14/17 nonfinite disagreements and large finite discrepancies,
matching limitations of the pinned extreme-argument behavior rather
than any global correctly-rounded guarantee.
