#include <errno.h>
#include <fenv.h>
#include <inttypes.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static int check(const char *entry, long double v, ptrdiff_t used, int err, uint64_t expected)
{
    uint64_t sig;
    uint16_t exp;
    memcpy(&sig, &v, 8);
    memcpy(&exp, (const char *)&v + 8, 2);
    if (exp == 1 && sig == expected && used == 18412 && err == 91) return 0;
    fprintf(stderr, "%s: %04" PRIx16 ":%016" PRIx64 " (%td bytes, errno %d); expected 0001:%016" PRIx64 "\n",
            entry, exp, sig, used, err, expected);
    return 1;
}

int main(int argc, char **argv)
{
    char buf[20000];
    wchar_t wide[20000];
    if (argc != 2 || (strcmp(argv[1], "velc") && strcmp(argv[1], "musl"))) return 2;
    int velc = !strcmp(argv[1], "velc");
    if (fesetround(FE_TONEAREST)) return 2;
    for (int i = 0; i < 3; ++i) {
        if (!fgets(buf, sizeof buf, stdin) || mbstowcs(wide, buf, sizeof wide / sizeof *wide) != 18414) return 3;
        // Below, at, and above the midpoint. The lower significand is even.
        uint64_t lo = UINT64_C(0x8000000000000002);
        uint64_t scan = lo + (i != 1);
        uint64_t text = velc ? lo + (i == 2) : scan;
        int n;
        long double narrow, w;
        char *tail;
        wchar_t *wend;
        errno = 91;
        narrow = strtold(buf, &tail);
        if (check("strtold", narrow, tail - buf, errno, text)) return 4;
        errno = 91;
        w = wcstold(wide, &wend);
        if (check("wcstold", w, wend - wide, errno, text)) return 5;
        errno = 91;
        if (sscanf(buf, "%Lf%n", &narrow, &n) != 1 || check("sscanf", narrow, n, errno, scan)) return 6;
        errno = 91;
        if (swscanf(wide, L"%Lf%n", &w, &n) != 1 || check("swscanf", w, n, errno, scan)) return 7;
    }
    if (fgetc(stdin) != EOF || ferror(stdin)) return 8;
    puts("binary80 full-ring midpoint neighbors checked");
    return 0;
}
