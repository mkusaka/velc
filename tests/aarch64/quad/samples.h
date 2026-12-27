/* Special values, boundaries and random operands. */
#include "record.h"
#define HI(h) ((u128)(h##ull) << 64)
static const u128 magnitudes[] = {
	0, 1, 2, HI(0x0000800000000000), HI(0x0000ffffffffffff) | ~0ull, HI(0x0001000000000000),
	HI(0x0001000000000000) | 1, HI(0x0002000000000000), HI(0x0070000000000000),
	HI(0x3c00000000000000), HI(0x3f8d000000000000), HI(0x3f8e000000000000), HI(0x3f8f000000000000),
	HI(0x3fc6000000000000), HI(0x3ffd000000000000), HI(0x3ffd555555555555) | 0x5555555555555555ull,
	HI(0x3ffdffffffffffff) | ~0ull, HI(0x3ffe000000000000), HI(0x3ffe000000000000) | 1,
	HI(0x3ffe921fb54442d1) | 0x8469898cc51701b8ull, HI(0x3ffeffffffffffff) | ~0ull,
	HI(0x3fff000000000000), HI(0x3fff000000000000) | 1, HI(0x3fff800000000000),
	HI(0x3fff921fb54442d1) | 0x8469898cc51701b8ull, HI(0x4000000000000000), HI(0x4000400000000000),
	HI(0x4000800000000000), HI(0x4001400000000000), HI(0x4002400000000000), HI(0x4002e00000000000),
	HI(0x4003000000000000), HI(0x401dffffffffffff) | 0xffff000000000000ull, HI(0x401e000000000000),
	HI(0x401dfffffffc0000), HI(0x401dfffffffa0000), HI(0x401e000000010000), HI(0x401e000000020000),
	HI(0x403dffffffffffff) | 0xfffc000000000000ull, HI(0x403dffffffffffff) | 0xfffe000000000000ull,
	HI(0x403e000000000000), HI(0x403e000000000000) | 0x1000000000000ull,
	HI(0x403e000000000000) | 0x2000000000000ull, HI(0x406effffffffffff) | ~0ull,
	HI(0x406f000000000000), HI(0x406f000000000000) | 1, HI(0x4070000000000000),
	HI(0x400c62e42fefa39e), HI(0x400d000000000000), HI(0x43ff000000000000), HI(0x7ffd000000000000),
	HI(0x7ffe000000000000), HI(0x7ffeffffffffffff) | ~0ull, HI(0x7fff000000000000),
	HI(0x7fff800000000000), HI(0x7fff800000000000) | 0x1234, HI(0x7fffc00000000000) | 5,
	HI(0x7fff000000000000) | 0x1234, HI(0x7fff400000000000),
};
#define MAGNITUDES (sizeof magnitudes / sizeof *magnitudes)
#define SPECIALS (2 * MAGNITUDES)
static u128 special(size_t i)
{
	return magnitudes[i / 2] | (u128)(i & 1) << 127;
}
/* kind 0: any exponent; 1: near one; 2: |x| < 2^14; 3: tiny or subnormal */
static u128 sample(int kind)
{
	u128 f = ((u128)next() << 64 | next()) & (((u128)1 << 112) - 1);
	uint64_t r = next();
	unsigned e;
	switch (r >> 8 & 7) {
	case 0: f &= ~(u128)0 << 64; break;
	case 1: f &= ~(u128)0 << 100; break;
	case 2: f |= ~(u128)0 >> 40; f &= ((u128)1 << 112) - 1; break;
	}
	switch (kind) {
	case 0: e = (r >> 16) % 0x7fff; break;
	case 1: e = 0x3fff - 4 + (r >> 16) % 8; break;
	case 2: e = 0x3fff - 60 + (r >> 16) % 75; break;
	default: e = (r >> 16) % 130; if (e < 8) { e = 0; f >>= (r >> 40) % 112; }
	}
	return f | (u128)e << 112 | (u128)(r & 1) << 127;
}
