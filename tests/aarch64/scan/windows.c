/* Compare assignments, status and the next byte across buffer boundaries. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct input { const char *p; size_t chunk; int error; };

static ssize_t pull(void *arg, char *buf, size_t len)
{
    struct input *s = arg;
    size_t n = strlen(s->p);
    if (!n && s->error) { errno = EIO; return -1; }
    if (n > len) n = len;
    if (n > s->chunk) n = s->chunk;
    memcpy(buf, s->p, n);
    s->p += n;
    return n;
}

static void check(const char *text, const char *format, size_t chunk, int unbuffered, int error)
{
    struct input s = {text, chunk, error};
    FILE *f = fopencookie(&s, "r", (cookie_io_functions_t){.read = pull});
    if (!f || (unbuffered && setvbuf(f, NULL, _IONBF, 0))) abort();
    int a = -7, b = -8, n = -1, m = -1;
    char word[8] = "", set[8] = "";
    errno = 0;
    int r = fscanf(f, format, &a, &n, &b, word, set, &m);
    int e = errno, end = !!feof(f), failed = !!ferror(f);
    int next = fgetc(f);
    printf("%d %d %d %d %d [%s][%s] %d %d %d %d\n", r, a, n, b, m, word, set, e, end, failed, next);
    if (fclose(f)) abort();
}

/* Start inside a window. The width includes the sign but not the blanks;
 * the second conversion must start at the first digit left by the first. */
static void decimals(void)
{
    char text[] = ": \t-12345 +18446744073709551615!";
    FILE *f = fmemopen(text, sizeof text - 1, "r");
    if (!f || fgetc(f) != ':') abort();
    long a = 0;
    int b = 0, n = 0, m = 0;
    unsigned long c = 0;
    if (fscanf(f, "%ld%n", &a, &n) != 1 || a != -12345 || n != 8 || fgetc(f) != ' ') abort();
    if (fseek(f, 0, SEEK_SET) || fgetc(f) != ':') abort();
    a = n = 0;
    const char *format = "%4ld%n%d %lu%n";
    if (fscanf(f, format, &a, &n, &b, &c, &m) != 3 || a != -123 || n != 6 || b != 45 ||
        c != ~0UL || m != sizeof text - 3 || fgetc(f) != '!' || fclose(f)) abort();
    a = b = c = n = m = 0;
    if (sscanf(text + 1, format, &a, &n, &b, &c, &m) != 3 || a != -123 || n != 6 || b != 45 ||
        c != ~0UL || m != sizeof text - 3) abort();
}

static void floating(size_t chunk, int unbuffered)
{
    struct input s = {" +12.5e-2!", chunk, 0};
    FILE *f = fopencookie(&s, "r", (cookie_io_functions_t){.read = pull});
    if (!f || (unbuffered && setvbuf(f, NULL, _IONBF, 0))) abort();
    double x = 0;
    int n = -1;
    if (fscanf(f, "%lf%n", &x, &n) != 1 || x != 0.125 || n != 9 || fgetc(f) != '!' || fclose(f)) abort();
}

int main(void)
{
    decimals();
    for (int unbuffered = 0; unbuffered < 2; unbuffered++)
        for (size_t chunk = 1; chunk <= 64; chunk *= 4)
            floating(chunk, unbuffered);
    const char *cases[] = {"", "  ", "+", "-!", "0x", "0x!", "0b101!", "0Xf!", "-123", "1234567!",
                           "  -012:7 abc XYZ!", "7:+", "1:9 z AB", "\t+5:23 hello QRS."};
    for (int unbuffered = 0; unbuffered < 2; unbuffered++)
        for (int error = 0; error < 2; error++)
            for (size_t chunk = 1; chunk <= 64; chunk *= 4)
                for (size_t i = 0; i < sizeof cases / sizeof *cases; i++) {
                    check(cases[i], "%i%n:%d%7s %7[A-Z]%n", chunk, unbuffered, error);
                    check(cases[i], "%2i%n:%d%7s %7[A-Z]%n", chunk, unbuffered, error);
                }
}
