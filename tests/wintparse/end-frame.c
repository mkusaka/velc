#include <errno.h>
#include <stddef.h>
#include <stdio.h>
#include <wchar.h>

union example {
    wchar_t text[128];
    struct {
        wchar_t prefix[96];
        wchar_t *end;
    } result;
};
_Static_assert(offsetof(union example, result.end) == 96 * sizeof(wchar_t),
               "the writable end cell lies in the unread tail");

int main(void)
{
    union example u;
    for (size_t i = 0; i < 127; ++i) u.text[i] = L'x';
    u.text[0] = L'7';
    u.text[127] = L'\0';
    wchar_t *next = u.text + 1;
    errno = EBUSY;
    if (wcstol(u.text, &u.result.end, 10) != 7 ||
        u.result.end != next || errno != EBUSY) return 1;
    puts("PASS wcstol: end pointer stored in the unread input tail");
    return 0;
}
