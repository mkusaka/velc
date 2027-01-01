#include <errno.h>
#include <fenv.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct record { uint64_t mant; uint16_t se; int16_t end; int32_t flags, err, reserved; };
_Static_assert(sizeof(struct record) == 24, "record format");

int main(int argc, char **argv)
{
    char text[128];
    struct record records[256];
    size_t used = 0;
    if (fesetround(FE_TONEAREST)) return 1;
    if (argc == 2) {
        unsigned pc = atoi(argv[1]);
        unsigned short cw;
        if (pc != 0 && pc != 2 && pc != 3) return 1;
        __asm__ volatile("fnstcw %0" : "=m"(cw));
        cw = (cw & ~0x300u) | (pc << 8);
        __asm__ volatile("fldcw %0" : : "m"(cw));
    }
    while (fgets(text, sizeof text, stdin)) {
        char *end;
        struct record r;
        if (feclearexcept(FE_ALL_EXCEPT)) return 2;
        errno = 91;
        long double value = strtold(text, &end);
        r.err = errno;
        r.flags = fetestexcept(FE_ALL_EXCEPT);
        r.end = end - text;
        r.reserved = 0;
        memcpy(&r.mant, &value, 8);
        memcpy(&r.se, (const char *)&value + 8, 2);
        if (*end != '!') return 3;
        records[used++] = r;
        if (used == 256) {
            if (fwrite(records, sizeof r, used, stdout) != used) return 4;
            used = 0;
        }
    }
    return ferror(stdin) || fwrite(records, sizeof(struct record), used, stdout) != used;
}
