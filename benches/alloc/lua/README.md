# Lua 5.4.7 allocation bursts
Three deterministic VM programs are run ten times (one warmup) on a single
pinned Linux CPU. Timing is child user+system CPU including startup, with
wall time also retained. The shuffled arms include the identical candidate ELF
twice as an A/A noise control. Each output must match, and stderr must be empty.
Use compare.py --musl FILE --glibc FILE --before FILE --candidate FILE --output
FILE with embeddings built from the same 27 pinned upstream source files and
tests/lua/embed.c; musl and both velc arms share those app objects. glibc was
independently compiled against its system SDK. The measured GC case creates
490,000 two-item tables and explicitly collects garbage between batches.
In this sample its median fell from 5512.772 ms to 88.834 ms (candidate A/A
85.856 ms, musl 98.552 ms, glibc 66.672 ms). Other Lua cases differ; this
is not a whole-libc or universal performance guarantee. Raw measurements are
in tier-comparison.json; that filename describes tested evidence only, not a
timing threshold required of arbitrary CI hardware.
