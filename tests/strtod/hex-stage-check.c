#include <fenv.h>
#include <stdint.h>
#include <stdio.h>

struct image { uint64_t mant, se; };
extern struct image __velc_hex80_stage(uint64_t, uint64_t, uint16_t, int, _Bool);

static uint16_t control(void) {
    uint16_t c;
    __asm__ volatile("fnstcw %0":"=m"(c));
    return c;
}

static void restore(uint16_t c) {
    __asm__ volatile("fldcw %0"::"m"(c):"memory");
}

int main(void) {
    static const int rounds[] = {FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO};
    static const int scales[] = {-16520, -16477, -16445, -16415, -63, -8, 0, 20, 16352, 16353};
    static const uint64_t heads[] = {0x80000000, 0x80000001, 0xffffffff, 0x100000001, 0x1ffffffff};
    static const uint64_t tails[] = {0, 1, 2, UINT64_C(1)<<36, (UINT64_C(1)<<37)-1};
    uint16_t saved = control();
    unsigned checks = 0;
    for (unsigned p=0; p<4; ++p) for (unsigned r=0; r<4; ++r) {
        if (fesetround(rounds[r])) return 1;
        uint16_t cw = (uint16_t)((control() & ~0x300u) | p<<8 | 63u);
        restore(cw);
        for (unsigned neg=0; neg<2; ++neg) for (unsigned b=0; b<3; ++b) {
            uint16_t bias = b ? (uint16_t)((16478 - 32*b) | neg<<15) : 0;
            for (unsigned h=0; h<5; ++h) for (unsigned t=0; t<5; ++t) for (unsigned s=0; s<10; ++s) {
                if (feclearexcept(FE_ALL_EXCEPT)) return 2;
                if ((h&1) && feraiseexcept(FE_DIVBYZERO)) return 3;
                uint16_t before, sw;
                __asm__ volatile("fnstsw %0":"=a"(before));
                struct image x = __velc_hex80_stage(heads[h], tails[t], bias, scales[s], neg);
                uint32_t mx;
                __asm__ volatile("fnstsw %0":"=a"(sw));
                __asm__ volatile("stmxcsr %0":"=m"(mx));
                if (control()!=cw || ((sw^before)&0x3800u)) return 4;
                printf("%016llx %016llx %02x %02x\n", (unsigned long long)x.mant, (unsigned long long)x.se, sw&63u, mx&63u);
                ++checks;
            }
        }
    }
    restore(saved);
    printf("records=%u\n", checks);
    return checks==24000 ? 0 : 5;
}
