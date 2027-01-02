#include <assert.h>
#include <fenv.h>
#include <float.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

_Static_assert(LDBL_MANT_DIG == 113, "native binary128 required");

int main(void)
{
    static const int exponents[] = {-34, -33, -32, -31, -3, 0, 27, 28, 31, 32, 33, 34};
    static const int modes[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    static const long double seeds[] = {
        1.0L, 1.125L, 1.2345678912345678912345678912345678L,
        0x1.ffff123456789abcdef012345678p0L, 0x1.ffffffffffffffffffffffffffffp0L,
    };
    static const char *const formats[] = {"%.*Lf", "%+#55.*Le", "%-#42.*LG"};
    static const int precisions[] = {0, 1, 18, 36, 110};
    for (size_t m = 0; m < sizeof modes / sizeof *modes; m++) {
        assert(!fesetround(modes[m]));
        for (size_t e = 0; e < sizeof exponents / sizeof *exponents; e++)
            for (size_t s = 0; s < sizeof seeds / sizeof *seeds; s++)
                for (int sign = 0; sign < 2; sign++) {
                    long double x = ldexpl(sign ? -seeds[s] : seeds[s], exponents[e]);
                    for (size_t f = 0; f < sizeof formats / sizeof *formats; f++)
                        for (size_t p = 0; p < sizeof precisions / sizeof *precisions; p++) {
                            char full[144], short_buf[7] = "......";
                            feclearexcept(FE_ALL_EXCEPT);
                            int n = snprintf(full, sizeof full, formats[f], precisions[p], x);
                            int flags = fetestexcept(FE_INEXACT | FE_UNDERFLOW);
                            assert(n > 0 && (size_t)n == strlen(full));
                            assert(snprintf(short_buf, 5, formats[f], precisions[p], x) == n);
                            assert(!memcmp(short_buf, full, n < 4 ? (size_t)n : 4));
                            assert(short_buf[n < 4 ? n : 4] == 0 && short_buf[5] == '.');
                            printf("%d %d [%s]\n", n, flags, full);
                        }
                }
    }
    return 0;
}
