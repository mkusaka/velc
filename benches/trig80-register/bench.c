#define _POSIX_C_SOURCE 200809L
#include <float.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

extern void sincosl(long double, long double *, long double *);
_Static_assert(sizeof(long double) == 16 && LDBL_MANT_DIG == 64 &&
               LDBL_MAX_EXP == 16384, "SysV x86-64 binary80");
enum { N = 4096 };
static long double input[N];
static unsigned char result[N][20];
static long double (*volatile s_fn)(long double) = sinl;
static long double (*volatile c_fn)(long double) = cosl;
static void (*volatile sc_fn)(long double, long double *, long double *) = sincosl;

static uint64_t advance(uint64_t s)
{
    s ^= s >> 12;
    s ^= s << 25;
    return s ^ (s >> 27);
}

static void init(unsigned band, uint64_t seed)
{
    static const int start[] = {-24, 4, 800, -31};
    static const unsigned span[] = {24, 20, 15584, 76};
    uint64_t state = UINT64_C(0x72691e63aa75cf01) ^ seed;
    for (unsigned i=0; i<N; ++i) {
        state = advance(state);
        uint64_t m = (state * UINT64_C(2685821657736338717)) | (UINT64_C(1)<<63);
        state = advance(state);
        uint16_t e = (uint16_t)(16383+start[band]+(int)(state%span[band]));
        e |= (uint16_t)((state >> 63) << 15);
        unsigned char bits[16] = {0};
        memcpy(bits, &m, 8);
        memcpy(bits+8, &e, 2);
        memcpy(&input[i], bits, 16);
    }
}

static int64_t ns(void)
{
    struct timespec t;
    if (clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t)) abort();
    return (int64_t)t.tv_sec * INT64_C(1000000000) + t.tv_nsec;
}

int main(int argc, char **argv)
{
    if (argc!=6 || argv[1][0]<'0' || argv[1][0]>'3' ||
        argv[2][0]<'0' || argv[2][0]>'2') return 2;
    unsigned band = (unsigned)(argv[1][0]-'0');
    unsigned op = (unsigned)(argv[2][0]-'0');
    unsigned rounds = (unsigned)strtoul(argv[3],NULL,10);
    if (!rounds || rounds>4096) return 2;
    init(band, strtoull(argv[5],NULL,10));
    int64_t start = ns();
    for (unsigned r=0; r<rounds; ++r) {
        for (unsigned i=0; i<N; ++i) {
            long double y;
            long double z = 0;
            if (op==0) y=s_fn(input[i]);
            else if (op==1) y=c_fn(input[i]);
            else sc_fn(input[i],&y,&z);
            memcpy(result[i],&y,10);
            memcpy(result[i]+10,&z,10);
        }
        /* Observe all result bytes each pass without hashing in the timed loop. */
        __asm__ __volatile__("" : : "m"(result) : "memory");
    }
    int64_t elapsed = ns() - start;
    if (argv[4][0]=='r')
        return fwrite(result, sizeof result, 1, stdout) != 1;
    uint64_t h=UINT64_C(14695981039346656037);
    for (unsigned i=0; i<N; ++i)
        for (unsigned j=0; j<20; ++j)
            h=(h^result[i][j])*UINT64_C(1099511628211);
    printf("%lld %u %016llx\n",(long long)elapsed,rounds*N,(unsigned long long)h);
    return 0;
}
