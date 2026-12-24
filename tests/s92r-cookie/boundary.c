#define _GNU_SOURCE
#include <errno.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

struct fixture { int count, zero, close, fail; size_t used; char bytes[8]; };

static ssize_t writer(void *state, const char *p, size_t n)
{
    struct fixture *f = state;
    if (n == 0) {
        if (p != NULL) { errno = EIO; return -1; }
        ++f->zero;
        if (f->fail) { errno = ERANGE; return -1; }
        return 0;
    }
    ++f->count;
    if (n > sizeof(f->bytes) - f->used) { errno = EIO; return -1; }
    memcpy(f->bytes + f->used, p, n);
    f->used += n;
    return (ssize_t)n;
}

static int closed(void *state)
{
    struct fixture *f = state;
    ++f->close;
    return 0;
}

static int run(int which, int fail)
{
    struct fixture f = {.fail = fail};
    cookie_io_functions_t callbacks = {.write = writer, .close = closed};
    FILE *s = fopencookie(&f, "w", callbacks);
    if (!s) return 1;
    if (setvbuf(s, NULL, _IOFBF, 128) != 0) return 2;
    if (fwrite("abc", 1, 3, s) != 3 || f.count != 0) return 3;
    errno = 67;
    int rc = which == 0 ? fflush(s) : which == 1 ? fflush(NULL) : fclose(s);
    if (rc != (fail ? EOF : 0) || errno != (fail ? ERANGE : 67)) return 4;
    if (f.count != 1 || f.zero != 1 || f.used != 3 || memcmp(f.bytes,"abc",3)) return 5;
    if (which != 2 && (!!ferror(s) != fail || fclose(s) != 0)) return 6;
    if (f.count != 1 || f.zero != 1 || f.close != 1) return 7;
    return 0;
}

int main(void)
{
    for (int which = 0; which != 3; ++which)
        for (int fail = 0; fail != 2; ++fail) {
            int r = run(which, fail);
            if (r != 0) return 32 + which * 16 + fail * 8 + r;
        }
    return 0;
}
