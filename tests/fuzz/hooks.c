/* What the instrumentation calls, and its counters. For the target loader this
 * file is a part of libc.so, elsewhere of the worker. */
#include <stddef.h>
#include "shared.h"

/* Coverage. The sections exist only if a unit is instrumented. */
extern unsigned char __start___sancov_cntrs[] __attribute__((weak, visibility("hidden")));
extern unsigned char __stop___sancov_cntrs[] __attribute__((weak, visibility("hidden")));
extern unsigned char __start___llvm_prf_cnts[] __attribute__((weak, visibility("hidden")));
extern unsigned char __stop___llvm_prf_cnts[] __attribute__((weak, visibility("hidden")));
int __llvm_profile_runtime;
void __sanitizer_cov_8bit_counters_init(void *a, void *b) { (void)a, (void)b; }
void __sanitizer_cov_pcs_init(void *a, void *b) { (void)a, (void)b; }
/* Loops compare millions of times, so only some comparisons of an input are kept. */
static int budget;
static unsigned calls, sparse, turn;
static struct shared *shared;
/* All of this is static: a loader that has not relocated itself yet calls the hooks too. */
void fuzz_watch(struct shared *s, int most, unsigned mask) { shared = s, budget = most, sparse = mask; }
/* Keeps what the hooks count, or goes back to it. Where they write, and what of it
 * stays in a register, follows from these counts. */
void fuzz_rewind(int back)
{
	static int b;
	static unsigned c, t, r;
	if (back) budget = b, calls = c, turn = t, shared->ring_at = r;
	else b = budget, c = calls, t = turn, r = shared->ring_at;
}
static inline void operands(uint64_t a, uint64_t b, unsigned size)
{
	if (budget <= 0 || a == b || calls++ & sparse) return;
	struct shared *s = shared;
	budget--;
	unsigned i = s->ring_at++ % RING;
	s->ring[i].a = a, s->ring[i].b = b, s->ring[i].size = size;
}
void __sanitizer_cov_trace_cmp1(uint8_t a, uint8_t b) { operands(a, b, 1); }
void __sanitizer_cov_trace_cmp2(uint16_t a, uint16_t b) { operands(a, b, 2); }
void __sanitizer_cov_trace_cmp4(uint32_t a, uint32_t b) { operands(a, b, 4); }
void __sanitizer_cov_trace_cmp8(uint64_t a, uint64_t b) { operands(a, b, 8); }
void __sanitizer_cov_trace_const_cmp1(uint8_t a, uint8_t b) { operands(b, a, 1); }
void __sanitizer_cov_trace_const_cmp2(uint16_t a, uint16_t b) { operands(b, a, 2); }
void __sanitizer_cov_trace_const_cmp4(uint32_t a, uint32_t b) { operands(b, a, 4); }
void __sanitizer_cov_trace_const_cmp8(uint64_t a, uint64_t b) { operands(b, a, 8); }
void __sanitizer_cov_trace_switch(uint64_t value, uint64_t *cases)
{
	if (cases[0]) operands(value, cases[2 + turn++ % cases[0]], cases[1] / 8 ? cases[1] / 8 : 1);
}

/* Where the counters are: of edges (kind 0) or of regions (kind 1). */
unsigned char *fuzz_counters(int kind, size_t *n)
{
	unsigned char *from = kind ? __start___llvm_prf_cnts : __start___sancov_cntrs;
	*n = from ? (kind ? __stop___llvm_prf_cnts : __stop___sancov_cntrs) - from : 0;
	return from;
}
