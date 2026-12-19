/* Only private, owned normal strings and arithmetic/lexical boundary values. */
#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

_Static_assert(sizeof(unsigned long)==8, "Linux x86_64 LP64");
extern unsigned long __pleval(const char *, unsigned long);

struct item {
    const char *literal;
    unsigned long count, result;
    int error;
};
static unsigned passed;
static int test(const struct item *t, const char *ptr, int expected)
{
    errno=expected;
    unsigned long got=__pleval(ptr,t->count);
    int actual=errno;
    if (got!=t->result || actual!=(t->error ? t->error : expected)) {
        fprintf(stderr,"case %u: value %lu != %lu, errno %d != %d\n",
                passed,got,t->result,actual,t->error ? t->error : expected);
        return 1;
    }
    ++passed;
    return 0;
}

static int guarded(const struct item *t, size_t length, size_t page)
{
    char *base=mmap(NULL,page*2,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if (base==MAP_FAILED) return 1;
    char *dst=base+page-length;
    memcpy(dst,t->literal,length);
    int failure=mprotect(base,page,PROT_READ) || mprotect(base+page,page,PROT_NONE);
    if (!failure) failure=test(t,dst,EDOM) || test(t,dst,EINVAL);
    return munmap(base,page*2) || failure;
}
int main(void)
{
    static const struct item ordinary[]={
        {"n != 1;",1,0,0}, {"n != 1;",21,1,0},
        {"n % 10 == 1 && n % 100 != 11 ? 0 : 1;",21,0,0},
        {"n % 10 == 1 && n % 100 != 11 ? 0 : 1;",11,1,0},
        {"n == 1 ? 0 : n == 2 ? 1 : 2;",2,1,0},
        {"n == 1 ? 0 : n == 2 ? 1 : 2;",5,2,0},
        {"n+2*3; trailing bytes irrelevant",2,8,0},
        {"(n+2)*3;",2,12,0}, {"50/5/2;",0,5,0},
        {"n;",ULONG_MAX,ULONG_MAX,0}, {"1-2;",0,ULONG_MAX,0},
        {"18446744073709551614;",0,ULONG_MAX-1,0},
        {"18446744073709551615;",0,ULONG_MAX,0},
        {"18446744073709551616;",0,ULONG_MAX,ERANGE},
        {"0000000000018446744073709551616;",0,ULONG_MAX,ERANGE},
        {"18446744073709551616",0,ULONG_MAX,ERANGE},
        {"n != 1",1,ULONG_MAX,0}
    };
    for (size_t i=0;i<sizeof(ordinary)/sizeof(*ordinary);++i)
        if (test(&ordinary[i], ordinary[i].literal, EDOM) ||
            test(&ordinary[i], ordinary[i].literal, EINVAL)) return 1;
    const long p=sysconf(_SC_PAGESIZE);
    if (p<4096 || p>65536) return 2;
    /* Ends exactly on delimiter (no trailing NUL within owned bytes) or
     * on NUL, followed by an inaccessible owned guard page. */
    if (guarded(&ordinary[6],4+2,(size_t)p)) return 3; /* "n+2*3;" */
    if (guarded(&ordinary[12],strlen(ordinary[12].literal),(size_t)p)) return 4;
    if (guarded(&ordinary[13],strlen(ordinary[13].literal),(size_t)p)) return 5;
    if (guarded(&ordinary[15],strlen(ordinary[15].literal)+1,(size_t)p)) return 6;
    if (guarded(&ordinary[16],strlen(ordinary[16].literal)+1,(size_t)p)) return 7;
    printf("%u owned prefix/value/errno checks passed\n",passed);
    return 0;
}
