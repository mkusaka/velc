#include <errno.h>
#include <inttypes.h>
#include <limits.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
_Static_assert(sizeof(unsigned long)==sizeof(uint64_t) && sizeof(size_t)==8, "x86_64 LP64 only");

extern unsigned long __pleval(const char *, unsigned long);
struct report { uint64_t value; size_t at, reductions; uint64_t rejected; };
extern struct report velc_pleval_test_grammar(size_t, uint64_t);
struct row { const char *expression; size_t consumed, reductions; };
#include "cases.h"

int main(void)
{
    static const uint64_t counts[] = {0,1,2,3,4,5,11,19,20,21,22,32,99,100,101,
        UINT32_MAX, UINT64_C(1)<<32, UINT64_C(1)<<63, UINT64_MAX};
    size_t passed=0;
    for (size_t i=0; i<sizeof(cases)/sizeof(*cases); ++i) {
        const struct row *const q=&cases[i];
        for (size_t j=0; j<sizeof(counts)/sizeof(*counts); ++j) {
            const int seed=(i+j)%2 ? EDOM : EINVAL;
            errno=seed;
            const uint64_t ref=__pleval(q->expression,counts[j]);
            const int er=errno;
            const struct report r=velc_pleval_test_grammar(i,counts[j]);
            if (r.rejected || r.value!=ref || er!=seed || r.at!=q->consumed || r.reductions!=q->reductions) {
                fprintf(stderr,"case %zu n=%" PRIu64 ": candidate rejected=%" PRIu64
                    " got=%" PRIu64 "/%zu/%zu, ref=%" PRIu64 "/%zu/%zu errno=%d\n",
                    i,counts[j],r.rejected,r.value,r.at,r.reductions,ref,q->consumed,q->reductions,er);
                return 1;
            }
            ++passed;
        }
    }
    printf("%zu normal grammar comparisons matched\n",passed);
    return 0;
}
