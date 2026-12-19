#include <stdint.h>
#include <stdlib.h>
#include <unistd.h>

extern int __cxa_atexit(void (*)(void *), void *, void *);
extern void __cxa_finalize(void *);

static int seen, run = 0;
static void plain(void) { _Exit(91); }

static void recorder(void *arg) {
    const int id = (int)(uintptr_t)arg;
    const int expected = seen == 0 ? 69 : seen <= 40 ? 140-seen : 109-seen;
    if (id != expected || seen >= 110) _Exit(92);
    ++seen;
    if (id == 69) {
        for (int i = 100; i < 140; ++i)
            if (__cxa_atexit(recorder, (void *)(uintptr_t)i, NULL)) _Exit(93);
    }
}
static void recursive(void) { exit(94); }

__attribute__((destructor))
static void validator(void) {
    if (run != 1 || seen != 110 || atexit(plain) != -1) _Exit(95);
    static const char ok[] = "multi-block LIFO, reentrant grow, finalized registration rejected\n";
    if (write(1,ok,sizeof ok-1) != (ssize_t)(sizeof ok-1)) _Exit(96);
}

int main(int argc, char **argv) {
    if (argc != 2) return 98;
    if (argv[1][0] == 'r') {
        if (atexit(recursive)) _Exit(99);
        return 100;
    }
    if (argv[1][0] == 'i') {
        if (atexit(plain)) _Exit(101);
        _Exit(46);
    }
    run = 1;
    for (int i = 0; i < 70; ++i) {
        if (__cxa_atexit(recorder, (void *)(uintptr_t)i, NULL)) _Exit(102);
    }
    __cxa_finalize(NULL);
    if (seen != 0) _Exit(103);
    return 45;
}
