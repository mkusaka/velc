#include <errno.h>
#include <fenv.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void)
{
    static const char text[] = "1.0000000000000000000542101086242752217003726400434970855712890625";
    if (fesetround(FE_TONEAREST) || feclearexcept(FE_ALL_EXCEPT)) return 1;
    unsigned short cw, after;
    __asm__ volatile("fnstcw %0" : "=m"(cw));
    cw |= 0x33f; /* PC64, all exceptions masked. */
    __asm__ volatile("fldcw %0" :: "m"(cw) : "memory");
    char *end;
    errno = 93;
    long double value = strtold(text, &end);
    int err = errno;
    __asm__ volatile("fnstcw %0" : "=m"(after));
    uint64_t mantissa;
    uint16_t exponent;
    memcpy(&mantissa, &value, sizeof mantissa);
    memcpy(&exponent, (const char *)&value + 8, sizeof exponent);
    if (end != text + sizeof text - 1 || err != 93 || after != cw) return 2;
    if (exponent != 0x3fff || mantissa != UINT64_C(0x8000000000000000)) {
        printf("x87 half-tail: %04x:%016llx\n", (unsigned)exponent, (unsigned long long)mantissa);
        return 4;
    }
    return 0;
}
