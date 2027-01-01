#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

_Static_assert(sizeof(long) == 8, "LP64 integer entries");

struct test {
    const char *text;
    int base;
    ptrdiff_t end;
    uint64_t signed_word, unsigned_word;
    int signed_errno, unsigned_errno;
};

static const struct test cases[] = {
    {" \t-0x10z", 0, 7, UINT64_MAX - 15, UINT64_MAX - 15, 0, 0},
    {"0x?", 0, 1, 0, 0, 0, 0},
    {" \t-x", 0, 0, 0, 0, EINVAL, EINVAL},
    {"123", 1, 0, 0, 0, EINVAL, EINVAL},
    {"9223372036854775808!", 10, 19, INT64_MAX, UINT64_C(1) << 63, ERANGE, 0},
    {"-9223372036854775808!", 10, 20, UINT64_C(1) << 63, UINT64_C(1) << 63, 0, 0},
    {"18446744073709551616!", 10, 20, INT64_MAX, UINT64_MAX, ERANGE, ERANGE},
};

#define CHECK(fun, kind) do { \
    slot.end = NULL; \
    errno = EBUSY; \
    uint64_t word = (uint64_t)fun(t->text, out, t->base); \
    int observed = errno; \
    if (word != t->kind##_word || observed != (t->kind##_errno ? t->kind##_errno : EBUSY) || \
        (out && slot.end != t->text + t->end) || slot.before != 37 || slot.after != 81) { \
        fprintf(stderr, "%s: case %zu, end slot %d, errno %d\n", #fun, i, !!out, observed); \
        return 1; \
    } \
} while (0)

int main(void)
{
    for (size_t i = 0; i < sizeof cases / sizeof *cases; i++) {
        const struct test *t = &cases[i];
        for (unsigned with_slot = 0; with_slot < 2; with_slot++) {
            struct { unsigned before; char *end; unsigned after; } slot;
            slot.before = 37;
            slot.after = 81;
            char **out = with_slot ? &slot.end : NULL;
            CHECK(strtol, signed);
            CHECK(strtoll, signed);
            CHECK(strtoimax, signed);
            CHECK(strtoul, unsigned);
            CHECK(strtoull, unsigned);
            CHECK(strtoumax, unsigned);
        }
    }
    puts("Six LP64 entries: return, optional end slot and live errno agree");
    return 0;
}
