/* Shared record stream of the paired AArch64 long double tests. Two builds of
 * the same source write one record per case; compare.py counts them. */
#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#if LDBL_MANT_DIG != 113
#error these tests need a binary128 long double
#endif

typedef unsigned __int128 u128;
struct record {
	u128 in[3];
	u128 out[2];
	int64_t extra;
	uint32_t flags;
	int32_t err;
	char name[12];
	uint32_t mode;
};
_Static_assert(sizeof(struct record) == 112, "record layout");

static FILE *stream;
static const int modes[4] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
static int mode;

static u128 bits(long double x)
{
	u128 u;
	memcpy(&u, &x, 16);
	return u;
}
static long double value(u128 u)
{
	long double x;
	memcpy(&x, &u, 16);
	return x;
}
#ifndef SEED
#define SEED 0x9e3779b97f4a7c15u
#endif
static uint64_t state = SEED;
static uint64_t next(void)
{
	uint64_t z = state += 0x9e3779b97f4a7c15u;
	z = (z ^ z >> 30) * 0xbf58476d1ce4e5b9u;
	z = (z ^ z >> 27) * 0x94d049bb133111ebu;
	return z ^ z >> 31;
}
static void begin(void)
{
	errno = 0;
	fesetround(modes[mode]);
	feclearexcept(FE_ALL_EXCEPT);
}
static void finish(struct record *r, const char *name)
{
	r->flags = fetestexcept(FE_ALL_EXCEPT);
	r->err = errno;
	fesetround(FE_TONEAREST);
	r->mode = mode;
	strncpy(r->name, name, sizeof r->name);
	if (fwrite(r, sizeof *r, 1, stream) != 1)
		abort();
}
