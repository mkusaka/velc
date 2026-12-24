/* remquol against exact integer remainders. musl's 113-bit branch reads the low
 * word of y from x, which only a velc_fp_exact_ieee build of quad corrects. */
#include "samples.h"
int main(int argc, char **argv)
{
	int count = argc > 1 ? atoi(argv[1]) : 200000;
	long good = 0, bad = 0;
	for (int i = 0; i < count; i++) {
		u128 a = sample(1 + i % 2), b = sample(1 + i / 2 % 2);
		int q = 0;
		int ea = a >> 112 & 0x7fff, eb = b >> 112 & 0x7fff;
		if (ea - eb > 3000)
			continue;
		volatile long double x = value(a), y = value(b);
		u128 r = bits(remquol(x, y, &q));
		/* Exact long division of |x| by |y|, scaled by the smaller exponent. */
		u128 hidden = (u128)1 << 112, mask = hidden - 1;
		u128 ma = (a & mask) | hidden, mb = (b & mask) | hidden;
		unsigned n = 0;
		int e = eb, up;
		if (ea >= eb) {
			for (int k = ea; k > eb; k--) {
				if (ma >= mb) ma -= mb, n++;
				ma <<= 1, n <<= 1;
			}
			if (ma >= mb) ma -= mb, n++;
			up = 2 * ma > mb || (2 * ma == mb && n & 1);
			if (up) ma = mb - ma, n++;
		} else {
			up = ea == eb - 1 && ma > mb;
			e = ea;
			if (up) ma = 2 * mb - ma, n++;
		}
		int neg = (a >> 127) ^ up;
		long double want = ldexpl((long double)(ma >> 64) * 0x1p64L + (long double)(uint64_t)ma, e - 0x3fff - 112);
		if (neg) want = -want;
		if (ma == 0) want = a >> 127 ? -0.0L : 0.0L;
		int s = (a ^ b) >> 127 ? -(int)(n & 0x7fffffff) : (int)(n & 0x7fffffff);
		if (bits(want) == r && (q & 7) == (s & 7) && (q < 0) == (s < 0)) good++;
		else bad++;
	}
	printf("remquol exact check: correct %ld wrong %ld\n", good, bad);
	return bad != 0;
}
