# S56 binary80 trig x87 register-retention benchmark

CPU 2 on Linux x86-64, 15 shuffled rounds per corpus, 24 passes of
4096 inputs per timed process (CPU rather than wall time). The four
bands are chosen by unbiased binary80 exponent (small [-24,-1],
medium [4,23], huge [800,16383], mixed [-31,44]), with independent
signed binary80 significand RNG state per corpus. B uses a shared
owned assembly kernel that retains immutable rounded square and other
values on the x87 stack preserving final arithmetic and C1. A/a649 and
A2 are two executions of the exact former object on the same runtime;
S55 is the closest unchanged-source baseline (adding tanl only);
B uses identical S53 base runtime and only the changed trig member.
The user-facing performance conclusion uses S55 ratios, not a mix of
medians from binaries with different alignments. Musl 1.2.6 pinned and
host glibc 2.41 use the identical C object. Raw B/A/S55/musl output
buffers agree. Glibc differs within the separately recorded modest
exact-rational comparison tolerance; neither timing nor pair-vs-scalar
agreement is a proof of correct rounding.

S55-relative median pair call time improvement, main/held-out:
small 46.7%/49.4%, medium 27.0%/24.4%, mixed 31.5%/33.3%, huge 18.4%/20.9%.
Medium pair still runs 11–17% slower than pinned musl; small/mixed
compare within the noise band. Held-out small pair is about 15% slower
than glibc; medium/mixed/huge pairs are faster on these corpora.
No blanket throughput or hardware claim.

Rerun (all directories have owned crt1.o and libvelc.a):

    bash bench.sh OLD_A649 FINAL_B PINNED_MUSL_PREFIX
    ld -static -z noexecstack -o baseline-s55 UNCHANGED_S55/crt1.o bench.o UNCHANGED_S55/libvelc.a
    python3 run.py --cpu 2 --samples 15 --passes 24 --seed 563110 --corpus 281104
    mv rounds.jsonl seed-main.jsonl; mv validation.json seed-main-validation.json
    python3 run.py --cpu 2 --samples 15 --passes 24 --seed 566715 --corpus 1573302
    mv rounds.jsonl seed-holdout.jsonl; mv validation.json seed-holdout-validation.json

No executable or runtime library is included. Raw/shuffled timings,
validation digests and compiler/link input checksums are provided.

Supplemental receipts:
- S54 baseline trig member: a649f16e8eef54d54f51a6f52ee3612fe89bea3f1ee302da64ac330b7961ab74
- Actual S55 baseline trig member: 9b28ecc5ab77a7c19894c3761dd548a2b3b114acd1a10ae81176e4125f6b76d7
- Final v2 trig member: 23ad320db1f7004e61fb198218b063baebf4000b3b1698ac2b55991c6e6162bc
- Same-object pinned/native before-store x87 status corpus:
  bffe5fe1d2745819c364ae5e7c742df02e3702b88a57e487779f76a8a64722ab

An opaque memory barrier inside each timed pass makes every stored result
observable, but hashes run outside the timed loop. Every timed process
must produce the FNV output digest computed from a separately captured
untimed ABI byte buffer, and the untimed buffers have recorded SHA-256
receipts. The two corpus seeds are distinct from the shuffle seeds.
