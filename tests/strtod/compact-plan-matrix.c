#include <errno.h>
#include <fenv.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

/* A half-ulp prefix with a nonzero tail, at 99, 100 and 101 input units. */
#define TEN "0000000000"
#define ZEROS TEN TEN TEN TEN TEN TEN TEN TEN TEN TEN
#define MID "1.000000000000000000054210108624275221700372640043497085571289062"
#define HEX_HEAD "0x1.0000000000000001" TEN TEN TEN TEN TEN TEN TEN "00000"
static const char *marked[] = {
    "  +00012.0340e+002|X", " -00012.0340E-002|x", "+.75e-00|z",
    "2|e+", "2|e-", "2|E", "2|e++3", "2e+3|z",
    "-0.000e-99999999999999999999|!", "1e+429496729599|!", "-1E-429496729599|!",
    "1e-240|!", "1e-241|!", "1e240|!", "1e241|!", "0X1.4p2|!",
    HEX_HEAD "1p0|!", HEX_HEAD "01p0|!", HEX_HEAD "001p0|!",
    "-infinity|!", "nan(payload)|!", "0|x.p2", "0x1|p-",
    /* Exact and inexact quotients across the 32-bit divisor limit: 5^13 fits, 5^14 does not. */
    "3.14159265|!", "-3.14159265|!", "3.1250000000000|!", "-3.1250000000000|!",
    "3.1250000000001|!", "-3.1250000000001|!", "3.12500000000001|!", "-3.12500000000001|!",
    /* The e-241 inputs use the compact plan (scales -249, -250, -251).
       The e241 inputs use the workspace (scale 241). */
    "12.34567891e-241|!", "12.345678912e-241|!", "12.3456789123e-241|!",
    "12345678e241|!", "123456789e241|!", "1234567891e241|!",
    /* A shared 17-digit prefix, with opposite discarded tails. */
    "1.00000000000000000000e-300|!", "1.00000000000000009999e-300|!",
    "-9.99999999999999990000e300|!", "-9.99999999999999999999e300|!",
    /* Identical estimate, but below, at and above the first binary80 midpoint. */
    MID "49999999999999999999999999999999999999999999999|!",
    MID "5" TEN TEN TEN TEN "000000|!", MID "5" TEN TEN TEN TEN "000001|!",
    "-" MID "49999999999999999999999999999999999999999999999|!",
    "-" MID "5" TEN TEN TEN TEN "000000|!", "-" MID "5" TEN TEN TEN TEN "000001|!",
    /* Short power, padded input and a late nonzero after the prefix. */
    "1e300|!", "36893488147419103232." TEN TEN TEN TEN TEN TEN TEN TEN TEN "1|!",
    /* Equal floors: only the final decimal digit changes the inexact flag. */
    "1." ZEROS "0|!", "1." ZEROS "1|!", "-1." ZEROS "0|!", "-1." ZEROS "1|!"
};
static const int modes[] = {FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO};

int main(void) {
    unsigned rows = 0;
    for (unsigned m = 0; m < sizeof modes / sizeof *modes; ++m) {
        if (fesetround(modes[m])) return 1;
        for (unsigned i = 0; i < sizeof marked / sizeof *marked; ++i) {
            char input[128];
            wchar_t wide[128];
            size_t n = 0, expected = sizeof input;
            for (const char *p = marked[i]; *p; ++p) {
                if (*p == '|') expected = n;
                else {
                    if (n + 1 >= sizeof input) return 2;
                    input[n] = *p;
                    wide[n++] = (unsigned char)*p;
                }
            }
            input[n] = 0;
            wide[n] = 0;
            if (expected > n) return 3;
            for (unsigned w = 0; w < 2; ++w) {
                char *end;
                wchar_t *wend;
                errno = 91;
                if (feclearexcept(FE_ALL_EXCEPT)) return 4;
                long double val = w ? wcstold(wide, &wend) : strtold(input, &end);
                int err = errno, flags = fetestexcept(FE_ALL_EXCEPT);
                if (w ? wend != wide + expected : end != input + expected) return 5;
                unsigned char raw[10];
                memcpy(raw, &val, sizeof raw);
                for (unsigned j = 0; j < sizeof raw; ++j) printf("%02x", raw[j]);
                printf(":%u:%u:%u:%zu:%d:%d\n", m, i, w, expected, err, flags);
                ++rows;
            }
        }
    }
    printf("rows=%u\n", rows);
    return 0;
}
