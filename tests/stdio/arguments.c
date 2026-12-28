/* More arguments than there are registers for them, so that floating ones come
 * from the registers and then from the stack, where a long double is aligned. */
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>

static int through(char *to, size_t size, const char *format, ...)
{
    va_list first, second;
    va_start(first, format);
    va_copy(second, first);
    int n = vsnprintf(to, size, format, first);
    char again[512];
    int m = vsnprintf(again, sizeof again, format, second);
    va_end(second);
    va_end(first);
    return n == m && !strcmp(to, again) ? n : -1;
}

int main(void)
{
    char text[512];
    wchar_t wide[512];
    printf("%.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f\n",
           1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, 10.5, 11.5, 12.5);
    printf("%.1Lf %.1Lf %.1Lf %.1Lf %.1Lf %.1Lf %.1Lf %.1Lf %.1Lf %.1Lf %.1Lf\n",
           1.5L, 2.5L, 3.5L, 4.5L, 5.5L, 6.5L, 7.5L, 8.5L, 9.5L, 10.5L, 11.5L);
    /* A double before a long double leaves a gap on the stack, two leave none. */
    printf("%.1f %.1Lf %.1f %.1Lf %.1f %.1Lf %.1f %.1Lf %.1f %.1Lf %.1f %.1f %.1Lf %.1Lf %.1f %.1f\n",
           1.5, 2.5L, 3.5, 4.5L, 5.5, 6.5L, 7.5, 8.5L, 9.5, 10.5L, 11.5, 12.5, 13.5L, 14.5L, 15.5, 16.5);
    /* Integers and floating values share the stack, not the registers. */
    printf("%d %.1f %d %.1f %d %.1f %d %.1f %d %.1f %d %.1f %d %.1f %d %.1f %d %.1f %d %.1Lf %d %.1f %s\n",
           1, 1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5, 5.5, 6, 6.5, 7, 7.5, 8, 8.5, 9, 9.5, 10, 10.5L, 11, 11.5, "end");
    int n = through(text, sizeof text, "%.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1f %d %.1Lf %.1f %d %.1Lf",
                    1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9, 9.5L, 10.5, 11, 11.5L);
    printf("%d %s\n", n, text);
    n = swprintf(wide, 512, L"%.1f %.1Lf %.1f %.1f %.1f %.1f %.1f %.1f %.1f %.1Lf %.1f %.1Lf",
                 1.5, 2.5L, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 9.5, 10.5L, 11.5, 12.5L);
    printf("%d %ls\n", n, wide);
    return n < 0;
}
