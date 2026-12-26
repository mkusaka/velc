/* Blocks of malloc and its relatives: where they lie, what they hold, and what
   an error leaves. Every byte that the program has is written and read again. */
#include "gaps.h"
#include <malloc.h>
#include <pthread.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>

#define N 3000
struct block { unsigned char *at; size_t size; unsigned char mark; };
static struct block all[N], sorted[N];
static __thread unsigned long seed = 1;
static unsigned long number(void) { seed ^= seed << 13; seed ^= seed >> 7; return seed ^= seed << 17; }

static size_t some_size(void)
{
	unsigned long r = number();
	switch (r % 8) {
	case 0: return r / 8 % 20;
	case 1: return (16UL << r / 8 % 9) + r / 128 % 3 - 1;
	case 2: return 4064 + r / 8 % 80;
	case 3: return 4096 * (1 + r / 8 % 40) - 40 + r / 512 % 50;
	default: return r / 8 % 1200;
	}
}
static void mark(struct block *b) { memset(b->at, b->mark, b->size); }
static int holds(const unsigned char *p, size_t n, unsigned char c) { while (n--) if (*p++ != c) return 0; return 1; }
static int before(const void *a, const void *b) { const struct block *x = a, *y = b; return x->at < y->at ? -1 : x->at > y->at; }

/* The blocks that are alive, by address: does one reach into the next? */
static int overlaps(void)
{
	int n = 0, bad = 0;
	for (int i = 0; i < N; i++) if (all[i].at) sorted[n++] = all[i];
	qsort(sorted, n, sizeof *sorted, before);
	for (int i = 1; i < n; i++) bad += sorted[i].at < sorted[i - 1].at + sorted[i - 1].size + !sorted[i - 1].size;
	return bad;
}

static void churn(void)
{
	int crooked = 0, lost = 0, dirty = 0, crossed = 0, length = 0, touched = 0;
	for (int k = 0; k < 200000; k++) {
		struct block *b = all + number() % N, old = *b;
		size_t n = some_size(), align = 16;
		if (b->at) lost += !holds(b->at, b->size, b->mark);
		switch (number() % 4) {
		case 0:
			errno = 77; free(b->at); touched += errno != 77;
			b->at = 0; continue;
		case 1:
			if (n == 0 && b->at) n = 1;
			b->at = realloc(b->at, n);
			if (old.at) lost += !holds(b->at, n < old.size ? n : old.size, old.mark);
			break;
		case 2:
			free(b->at); b->at = calloc(n / 3, 3); n = n / 3 * 3;
			dirty += !holds(b->at, n, 0);
			break;
		default:
			free(b->at); align = 16UL << number() % 10; b->at = aligned_alloc(align, n);
		}
		b->size = n; b->mark = k; crooked += (uintptr_t)b->at % align != 0; length += malloc_usable_size(b->at) != n;
		mark(b);
		if (k % 4000 == 0) crossed += overlaps();
	}
	for (int i = 0; i < N; i++) { if (all[i].at) lost += !holds(all[i].at, all[i].size, all[i].mark); free(all[i].at); all[i].at = 0; }
	printf("churn: crooked %d lost %d dirty %d crossed %d length %d errno %d\n", crooked, lost, dirty, crossed, length, touched);
}

static void limits(void)
{
	size_t aligns[] = {0, 1, 2, 3, 8, 16, 24, 4096, 1UL << 34, 1UL << 35, 1UL << 36, 1UL << 63, -1UL};
	size_t sizes[] = {0, 1, 100, PTRDIFF_MAX - 8192UL, PTRDIFF_MAX, PTRDIFF_MAX + 1UL, SIZE_MAX - 4096, SIZE_MAX - 16, SIZE_MAX};
	for (int i = 0; i < 13; i++) for (int k = 0; k < 9; k++) {
		if (aligns[i] == 1UL << 34 && sizes[k] <= 100) continue; /* what the kernel has to give */
		errno = 0; void *p = aligned_alloc(aligns[i], sizes[k]);
		printf("align %zx size %zx: %d %d\n", aligns[i], sizes[k], !!p, errno); free(p);
		p = (void *)1; errno = 0; int e = posix_memalign(&p, aligns[i], sizes[k]);
		printf("  posix %d %d\n", e, p != (void *)1); if (!e) free(p);
	}
	for (int k = 3; k < 9; k++) {
		errno = 0; void *p = malloc(sizes[k]); printf("malloc %zx: %d %d\n", sizes[k], !!p, errno);
		errno = 0; p = calloc(sizes[k], 1); printf("calloc %zx: %d %d\n", sizes[k], !!p, errno);
		errno = 0; p = calloc(sizes[k] / 2 + 1, 2 + k); printf("product %zx: %d %d\n", sizes[k], !!p, errno);
		for (size_t n = 40; n < 1 << 20; n *= 50) {
			unsigned char *old = malloc(n); memset(old, k, n);
			errno = 0; p = realloc(old, sizes[k]);
			printf("realloc %zu %zx: %d %d kept %d length %d\n", n, sizes[k], !!p, errno, holds(old, n, k), malloc_usable_size(old) == n);
			errno = 0; p = reallocarray(old, sizes[k], 3);
			printf("reallocarray: %d %d kept %d\n", !!p, errno, holds(old, n, k)); free(old);
		}
	}
	printf("null %zu\n", malloc_usable_size(0)); free(0);
}

/* The kernel has no more memory. */
static void no_memory(void)
{
	fflush(stdout);
	if (!fork()) {
		size_t sizes[] = {40, 2000, 5000, 70000, 300000};
		unsigned char *p[5]; int kept = 0, none = 0;
		for (int i = 0; i < 5; i++) { p[i] = malloc(sizes[i]); memset(p[i], i + 1, sizes[i]); }
		struct rlimit l = {0, 0}; setrlimit(RLIMIT_AS, &l);
		for (int i = 0; i < 5; i++) {
			errno = 0; none += !realloc(p[i], 1 << 20) && errno == ENOMEM;
			kept += holds(p[i], sizes[i], i + 1) && malloc_usable_size(p[i]) == sizes[i];
		}
		errno = 0; none += !malloc(1 << 20) && errno == ENOMEM; errno = 0; none += !calloc(1 << 10, 1 << 10) && errno == ENOMEM;
		int got = 0; while (got < 1000000 && malloc(4000)) got++;
		for (int i = 0; i < 5; i++) free(p[i]);
		printf("no memory: kept %d none %d ends %d\n", kept, none, got < 1000000); fflush(stdout); _exit(0);
	}
	int s; wait(&s); printf("child %x\n", s);
}

/* A mapping that grows again and again, with other mappings in the way. */
static void growth(void)
{
	int bad = 0; void *between[400];
	for (int round = 0; round < 4; round++) {
		size_t n = 60000 + round; unsigned char *p = malloc(n); memset(p, 9, n);
		for (int i = 0; i < 100; i++) {
			size_t more = n + number() % 90000; p = realloc(p, more); bad += !holds(p, n, 9) || (uintptr_t)p % 16;
			memset(p, 9, more); n = more; between[round * 100 + i] = malloc(70000);
		}
		p = realloc(p, 100); bad += !holds(p, 100, 9); free(p);
	}
	for (int i = 0; i < 400; i++) free(between[i]);
	printf("growth: bad %d\n", bad);
}

/* Blocks that one thread gets and another gives back. */
static struct block *_Atomic slots[256]; static _Atomic int wrong;
static void *exchange(void *arg)
{
	seed = 99 + (long)arg;
	for (int k = 0; k < 60000; k++) {
		size_t n = sizeof(struct block) + number() % (k % 64 ? 700 : 90000);
		struct block *b = malloc(n); b->size = n - sizeof *b; b->mark = k; b->at = (void *)(b + 1); mark(b);
		if ((b = __atomic_exchange_n((struct block **)&slots[number() % 256], b, __ATOMIC_ACQ_REL))) {
			if (b->at != (void *)(b + 1) || !holds(b->at, b->size, b->mark)) wrong++;
			free(b);
		}
	}
	return 0;
}

int main(void)
{
	alarm(200);
	limits(); churn(); growth(); no_memory();
	pthread_t t[6]; for (long i = 0; i < 6; i++) pthread_create(t + i, 0, exchange, (void *)i);
	for (int i = 0; i < 6; i++) pthread_join(t[i], 0);
	for (int i = 0; i < 256; i++) { struct block *b = slots[i]; if (b && !holds(b->at, b->size, b->mark)) wrong++; free(b); }
	printf("threads: wrong %d\n", wrong);
	churn();
	return 0;
}
