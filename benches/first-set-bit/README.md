# First-set-bit native experiment
On AMD EPYC 9V74, GCC 14.2 and pinned musl 1.2.6, 195 shuffled matched
rounds covered ffs/ffsl/ffsll, with zero, random signed, odd, low- and
high-trailing-zero inputs. Every stream digest and aggregate result was
independently checked. Compare paired per-shape ratios to the byte-identical
old A/A; summary.txt reports medians and IQRs. Four nonzero input families
improved in this workload (at least 14% median on every such case, over 90%
on the high-tail cases); zero-only showed no stable change. glibc 2.41 is
dynamically linked here vs the static velc/musl arms, so this cannot establish
general libc or instruction-level latency superiority. Only the old archive's
common FFI member was replaced; the optimized member was byte-identical to
the verifier output. File paths in the provenance use provider labels.
Run bash run.sh with the arguments documented in that script and use a
new output destination. No cross-machine default performance guarantee.
