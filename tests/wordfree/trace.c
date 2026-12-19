#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

#ifdef WATCH_FREE
extern void __real_free(void *);
static uintptr_t expected[18];
static size_t at, length;
static int watching;
void trace_start(char **v, size_t off, size_t count)
{
    at=0; length=0;
    if(v) {
        if(count>=sizeof expected/sizeof *expected) abort();
        for(size_t i=0;i<count;i++) expected[length++]=(uintptr_t)v[off+i];
        expected[length++]=(uintptr_t)v;
    }
    watching=1;
}
int trace_finish(void) { watching=0; return at==length; }
void __wrap_free(void *p)
{
    if(watching) {
        if(at>=length || expected[at]!=(uintptr_t)p) abort();
        ++at;
    }
    __real_free(p);
}
#else
void trace_start(char **v, size_t off, size_t n) { (void)v; (void)off; (void)n; }
int trace_finish(void) { return 1; }
#endif
