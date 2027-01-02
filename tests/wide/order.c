#define _GNU_SOURCE
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <wchar.h>

_Static_assert(sizeof(wchar_t) == 4, "32-bit wchar_t");
#if defined(__aarch64__)
_Static_assert(WCHAR_MIN == 0, "unsigned wchar_t");
#else
_Static_assert(WCHAR_MIN == INT32_MIN, "signed wchar_t");
#endif

int main(void)
{
    const wchar_t words[] = { 0, 1, 0xd800, 0x10ffff, (wchar_t)0x80000000u, (wchar_t)0xffffffffu };
    locale_t loc = newlocale(LC_ALL_MASK, "C", 0);
    if (!loc) return 2;
    unsigned count = 0;
    for (unsigned i = 0; i < sizeof words / sizeof *words; i++) {
        for (unsigned j = 0; j < sizeof words / sizeof *words; j++) {
            wchar_t a[] = { 42, words[i], 0 };
            wchar_t b[] = { 42, words[j], 0 };
            int order = (words[i] > words[j]) - (words[i] < words[j]);
            if (wcscmp(a, b) != order || wcsncmp(a, b, 2) != order ||
                wcsncmp(a, b, 0) || wcsncmp(a, b, 1) ||
                wcscoll(a, b) != order || wcscoll_l(a, b, loc) != order) return 3;
            count++;
        }
    }
    const wchar_t suffixes[] = { 42, 42, 42, 0 };
    if (wcscmp(suffixes, suffixes + 1) != 1 || wcsncmp(suffixes, suffixes + 1, SIZE_MAX) != 1 ||
        wcscoll(suffixes, suffixes + 1) != 1 || wcscoll_l(suffixes, suffixes + 1, loc) != 1 ||
        wmemcmp(suffixes, suffixes + 1, 3) != 1) return 4;
    freelocale(loc);
    printf("wide compare: %u pairs and overlapping word views, signed wchar_t=%d\n", count, WCHAR_MIN < 0);
    return 0;
}
