#include <errno.h>
#include <fenv.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static const char *cases[] = {
    "1.5", "1.6", "1.7", "1.8", "1.9", "1.99", "1.99999999999999999999",
    "0.7", "0.8", "0.9", "0.99", "0.99999999999999999999",
    "17e100", "19e100", "17e-100", "19e-100", "2.50001", "3.107",
    "11.3", "77.75", "101.9", "129.7", "809.9",
    "1.0000000000000000000542101086242752217003726400434970855712890624",
    "1.0000000000000000000542101086242752217003726400434970855712890625",
    "1.0000000000000000000542101086242752217003726400434970855712890626",
    "1.0", "2.0",
    "5e-1", "5e-26", "5e-27", "5e-28", "5e-53", "5e-54", "5e-55",
    "5e-239", "5e-240", "5e-241", "1e240",
    /* The compact denominator uses the exponent minus the fractional digit count. */
    "1e-314", "1e-315", "1e-316", "0e-315", "1.3750012345e-300",
    "1.3750012345e-305", "1.3750012345e-306",
    "12.34567891e-315", "12.345678912e-315", "12.3456789123e-315",
    "00000.0001234", "00.000123e238", "4.567e+240",
    "99999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999e240",
    "999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999999e240"
};
static const int modes[] = {FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO};

int main(void) {
    unsigned rows = 0;
    for (unsigned m = 0; m < sizeof modes / sizeof *modes; ++m) {
        if (fesetround(modes[m])) return 1;
        for (unsigned i = 0; i < sizeof cases / sizeof *cases; ++i) {
            for (unsigned neg = 0; neg < 2; ++neg) {
                char s[160];
                wchar_t w[160];
                int n = snprintf(s, sizeof s, "%s%s!", neg ? "-" : "", cases[i]);
                if (n <= 0 || (size_t)n >= sizeof s) return 2;
                for (int j = 0; j <= n; ++j) w[j] = (unsigned char)s[j];
                for (unsigned wide = 0; wide < 2; ++wide) {
                    char *end;
                    wchar_t *wend;
                    errno = 91;
                    if (feclearexcept(FE_ALL_EXCEPT)) return 3;
                    long double val = wide ? wcstold(w, &wend) : strtold(s, &end);
                    int err = errno, flags = fetestexcept(FE_ALL_EXCEPT);
                    if ((wide ? wend != w + n - 1 : end != s + n - 1) || err != 91) return 4;
                    unsigned char image[10];
                    memcpy(image, &val, sizeof image);
                    for (unsigned j = 0; j < sizeof image; ++j) printf("%02x", image[j]);
                    printf(":%u:%u:%u:%u:%d:%d:%d\n", m, i, neg, wide, n-1, err, flags);
                    ++rows;
                }
            }
        }
    }
    printf("rows=%u\n",rows);
    return 0;
}
