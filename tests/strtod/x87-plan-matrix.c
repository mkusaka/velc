#include <errno.h>
#include <fenv.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const char *cases[] = {
    "1.9999999999999999999457898913757247782996273599565029144287109374",
    "1.9999999999999999999457898913757247782996273599565029144287109375",
    "1.9999999999999999999457898913757247782996273599565029144287109376",
    "1.999999999999999999891579782751449556599254719913005828857421875",
    "1.0000000000000000000542101086242752217003726400434970855712890625",
    "2.0", "18446744073709551615", "36893488147419103231",
    "1.23456789012345678901234567890123456789e-180",
    "1.23456789012345678901234567890123456789e180"
};
static const int roundings[] = {FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO};
static const unsigned precisions[] = {0, 2, 3};

static uint16_t get_control(void) {
    uint16_t cw;
    __asm__ volatile("fnstcw %0" : "=m"(cw) : : "memory");
    return cw;
}
static void set_control(uint16_t cw) {
    __asm__ volatile("fldcw %0" : : "m"(cw) : "memory");
}

int main(void) {
    uint16_t saved = get_control();
    unsigned rows = 0;
    for (unsigned pc = 0; pc < sizeof precisions / sizeof *precisions; ++pc) {
        for (unsigned rc = 0; rc < sizeof roundings / sizeof *roundings; ++rc) {
            if (fesetround(roundings[rc])) return 1;
            uint16_t cw = (uint16_t)((get_control() & ~0x300u) | precisions[pc] << 8);
            set_control(cw);
            for (unsigned i = 0; i < sizeof cases / sizeof *cases; ++i) {
                for (unsigned neg = 0; neg < 2; ++neg) {
                    for (unsigned preset = 0; preset < 2; ++preset) {
                        char s[80], *end;
                        int n = snprintf(s, sizeof s, "%s%s!", neg ? "-" : "", cases[i]);
                        if (n <= 0 || (size_t)n >= sizeof s) return 2;
                        if (feclearexcept(FE_ALL_EXCEPT)) return 3;
                        if (preset && feraiseexcept(FE_DIVBYZERO)) return 4;
                        errno = 91;
                        long double value = strtold(s, &end);
                        int err = errno, flags = fetestexcept(FE_ALL_EXCEPT);
                        if (end != s+n-1 || err != 91 || get_control() != cw ||
                            (preset && !(flags & FE_DIVBYZERO))) return 5;
                        unsigned char image[10];
                        memcpy(image, &value, sizeof image);
                        printf("%u:%u:%u:%u:%u:%d:%02x:",precisions[pc],rc,i,neg,preset,err,flags);
                        for (unsigned j = 0; j < sizeof image; ++j) printf("%02x", image[j]);
                        putchar('\n');
                        ++rows;
                    }
                }
            }
        }
    }
    set_control(saved);
    printf("rows=%u\n", rows);
    return 0;
}
