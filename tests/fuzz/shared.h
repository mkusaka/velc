/* The memory that the engine shares with its two workers. The engine is a
 * program of the host; a worker is one target linked with velc or with musl. */
#ifndef SHARED_H
#define SHARED_H
#include <stdint.h>

enum {
	BATCH = 512,                /* inputs that are handed over at once */
	INPUT_MAX = 8192,
	OUTPUT_MAX = 1 << 15,       /* bytes kept for one input; the rest is only hashed */
	EDGES_MAX = 1 << 17,
	COUNTERS_MAX = 1 << 20,
	RING = 4096,                /* a power of two */
	NAMES = 64,
	WORDS = 1 << 14,
	VELC = 0, MUSL = 1,
};
enum { UNCOMPARED = 1, DIED = 2, LATE = 4, FRESH = 8, ENDLESS = 16 };
enum { ASLEEP = 0, WORK = 1, DEAD = 2, QUIT = 3 };

struct result {
	uint32_t flags, size;       /* size of the output, also of what was not kept */
	uint32_t name;              /* of the exclusion if UNCOMPARED or ENDLESS */
	uint32_t signal;            /* if DIED */
	uint64_t pc, address, rest; /* rest: hash of the output behind OUTPUT_MAX */
	uint64_t nanoseconds;
};
struct shared {
	uint32_t state[2];          /* futexes */
	uint32_t at[2];             /* the input in work, for the time limit */
	uint32_t first[2], count;
	uint32_t both;              /* run each input with both kinds of guard */
	uint32_t coarse;            /* three classes of counts, for a small saved corpus */
	uint32_t edges, input_max;
	uint32_t ring_at;
	uint32_t sizes[BATCH];
	unsigned char in[BATCH][INPUT_MAX];
	struct result result[2][BATCH];
	unsigned char seen[EDGES_MAX];      /* bits of the count classes */
	struct { uint64_t a, b; uint32_t size; } ring[RING];    /* unequal operands */
	char names[NAMES][48];      /* exclusions, as the worker of velc met them */
	unsigned char words[WORDS]; /* dictionary: length, bytes, ..., 0 */
	uint32_t counter_bytes;     /* of a build with -Cinstrument-coverage, when its worker ends */
	unsigned char counters[COUNTERS_MAX];
	unsigned char out[2][BATCH][OUTPUT_MAX];
};
enum { SHARED_FD = 100 };
#endif
