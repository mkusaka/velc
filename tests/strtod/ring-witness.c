#include <errno.h>
#include <fenv.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

static void emit(long double v, int used, int err)
{
    uint64_t sig;
    uint16_t exp;
    memcpy(&sig, &v, 8);
    memcpy(&exp, (const char *)&v + 8, 2);
    printf(" %04" PRIx16 ":%016" PRIx64 "/%d/%d", exp, sig, used, err);
}

int main(void)
{
    char buf[20000];
    wchar_t wide[20000];
    if (fesetround(FE_TONEAREST)) return 2;
    while (fgets(buf, sizeof buf, stdin)) {
        if (mbstowcs(wide, buf, sizeof wide / sizeof *wide) < 18000) return 3;
        int n = 0;
        long double narrow, w;
        char *tail;
        wchar_t *wend;
        errno = 91;
        narrow = strtold(buf, &tail);
        emit(narrow, tail - buf, errno);
        errno = 91;
        w = wcstold(wide, &wend);
        emit(w, wend - wide, errno);
        errno = 91;
        if (sscanf(buf, "%Lf%n", &narrow, &n) != 1) return 4;
        emit(narrow, n, errno);
        errno = 91;
        if (swscanf(wide, L"%Lf%n", &w, &n) != 1) return 5;
        emit(w, n, errno);
        puts("");
    }
    return ferror(stdin) != 0;
}
