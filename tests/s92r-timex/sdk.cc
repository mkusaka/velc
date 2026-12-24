#include <stddef.h>
#include <sys/timex.h>

static_assert(sizeof(timex) == 208 && alignof(timex) == 8);
static_assert(offsetof(timex, modes) == 0);
static_assert(offsetof(timex, offset) == 8);
static_assert(offsetof(timex, status) == 40);
static_assert(offsetof(timex, time) == 72);
static_assert(offsetof(timex, shift) == 112);
static_assert(offsetof(timex, stabil) == 120);
static_assert(offsetof(timex, tai) == 160);
extern "C" int adjtimex(struct timex *);
extern "C" int clock_adjtime(clockid_t, struct timex *);
