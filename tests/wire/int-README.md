Fixed-width network byte-order integers on the native SysV ABI, with no
request, DNS resolution, or network dependency. ns_get32 returns unsigned
long and ns_put32 accepts long-width input, serializing exactly its low
32 bits on Linux x86_64. The 16-bit pair analogously uses unsigned int and
its low 16 bits. Caller arrays need only 2 or 4 live bytes, with no alignment
constraint; Rust arithmetic proofs specify exact endian output/reconstruction,
and the C raw read/write boundary is not proved. The same original test
object is linked with pinned musl and the native release objects; guard pages,
canaries, independent expected bytes, errno and exact binding metadata are
checked. Every 16-bit value is tested twice, once with high bits zero and
once with nonzero high bits, and 65,536 deterministically seeded 32-bit
samples include nonzero high LP64 bits.
