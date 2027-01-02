#include <errno.h>
#include <stdio.h>
#include <stdlib.h>

extern int __cxa_atexit(void (*)(void *), void *, void *);
extern void __cxa_finalize(void *);

static int handle;
static unsigned ran;

static void check_exit(void *arg)
{
    if (arg != &handle || ran++) _Exit(5);
    puts("PASS __cxa_finalize leaves the handle, errno and registered callback unchanged until exit");
}

int main(void)
{
    handle = 71;
    if (__cxa_atexit(check_exit, &handle, &handle)) return 1;
    errno = EINTR;
    __cxa_finalize(&handle);
    if (handle != 71 || ran || errno != EINTR) return 2;
    __cxa_finalize(NULL);
    if (handle != 71 || ran || errno != EINTR) return 3;
    return 0;
}
