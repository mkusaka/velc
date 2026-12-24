/* Fixed, owned inputs for the independent value-core API. No public velc ABI. */
#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

_Static_assert(sizeof(unsigned long) == sizeof(uint64_t), "x86_64 LP64 only");
extern unsigned long __pleval(const char *, unsigned long);
struct probe { uint64_t value, status; };
extern struct probe velc_pleval_test_binary(unsigned, uint64_t, uint64_t);
extern struct probe velc_pleval_test_decimal(unsigned, uint64_t, unsigned char);
extern struct probe velc_pleval_test_literal(unsigned, uint64_t);

static unsigned failures, count;
static void note(uint64_t rv, uint64_t status, int er, struct probe got, int old,
                 const char *expr, uint64_t n)
{
    ++count;
    if (rv == got.value && status == got.status && er == old) return;
    ++failures;
    fprintf(stderr, "row %u: %s n=%" PRIu64 " ref=%" PRIu64
            " expected-state=%" PRIu64 " got=%" PRIu64 "/%" PRIu64
            " errno=%d expected=%d\n", count, expr, n, rv, status,
            got.value, got.status, er, old);
}

static void binary_cases(void)
{
    static const char *const ops[] = { "||","&&","==","!=",">=","<=",">","<","+","-","*","%","/" };
    static const uint64_t values[] = {
        0,1,2,3,7,31,127,999999999,UINT32_MAX,UINT64_C(1)<<32,
        UINT64_C(1)<<63,UINT64_C(10000000000000000000),UINT64_MAX-1,UINT64_MAX
    };
    for (unsigned op = 0; op < sizeof(ops)/sizeof(*ops); ++op)
        for (unsigned i = 0; i < sizeof(values)/sizeof(*values); ++i)
            for (unsigned j = 0; j < sizeof(values)/sizeof(*values); ++j) {
                const uint64_t a=values[i], b=values[j];
                char sa[32], sb[32], expr[96];
                if (a == UINT64_MAX) strcpy(sa,"n"); else snprintf(sa,sizeof sa,"%" PRIu64,a);
                if (b == UINT64_MAX) strcpy(sb,"n"); else snprintf(sb,sizeof sb,"%" PRIu64,b);
                snprintf(expr,sizeof expr,"(%s %s %s);",sa,ops[op],sb);
                const int seed = (i+j)%2 ? EINVAL : EDOM;
                errno = seed;
                const uint64_t ref = __pleval(expr,ULONG_MAX);
                const int er = errno;
                const struct probe got=velc_pleval_test_binary(op,a,b);
                note(ref,op>=11 && b==0,er,got,seed,expr,UINT64_MAX);
            }
}

static void decimal_cases(void)
{
    static const char *const literals[] = {
        "0","1","9","10","99","1000000000000000000","1844674407370955160",
        "1844674407370955161","18446744073709551600","18446744073709551609",
        "18446744073709551610","18446744073709551614","18446744073709551615",
        "18446744073709551616","18446744073709551619","18446744073709551620",
        "99999999999999999999","000000000000000000000000000000000000000000000000000000000001",
        "000000000000000018446744073709551615","000000000000000018446744073709551616",
        "9223372036854775807","9223372036854775808","9223372036854775809",
        "4294967295","4294967296","4294967297","0000000010"
    };
    for (unsigned i=0; i<sizeof(literals)/sizeof(*literals); ++i) {
        const char *s=literals[i];
        struct probe step={0,0};
        char expr[96];
        snprintf(expr,sizeof expr," %s ;",s);
        for(const unsigned char *p=(const unsigned char *)s; *p; ++p)
            step=velc_pleval_test_decimal(step.status==0,step.value,*p-'0');
        const struct probe got=velc_pleval_test_literal(step.status==0,step.value);
        for(unsigned seed=1;seed<=2;++seed) {
            const int start=seed==1 ? EDOM : EINVAL;
            errno=start;
            const uint64_t ref=__pleval(expr,0);
            const int er=errno;
            const uint64_t state=er==ERANGE ? 3 : ref==UINT64_MAX ? 2 : 0;
            note(ref,state,er,got,state==3 ? ERANGE : start,expr,0);
        }
    }
}
int main(void)
{
    binary_cases();
    decimal_cases();
    printf("%u bounded value comparisons; failures=%u\n",count,failures);
    return failures != 0;
}
