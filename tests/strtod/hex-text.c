#define _GNU_SOURCE
#include <errno.h>
#include <fenv.h>
#include <float.h>
#include <signal.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/time.h>
#include <time.h>
#include <ucontext.h>
#include <unistd.h>
#include <wchar.h>

static const char *const names[] = {"strtof", "strtod", "strtold", "wcstof", "wcstod", "wcstold"};
static const char *const cases[] = {
    "short", "digits16", "long", "exponent", "boundary", "underflow", "overflow", "partial", "decimal", "decimal-long",
    "m27-f32", "m27-f64", "m27-quad", "m105-f32", "m105-f64", "m105-long",
    "m106-f32", "m106-f64", "m106-long", "signed-zero", "no-digit", "leading-zeros",
};
static const char *const text[] = {
    "0x1.2!", "0x1.abcdef012345678!",
    "-0x1.abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef!",
    "0x1.abcdef012345678p-32!", "0x1.000001000000080100000000000000001p0!",
    "0x80000001.8p-16446!", "0x1.ffffffffffffffffp16384!", "0x1.2p+!",
    "3.14159265!", "3.14159265358979323846264338327950288419716939937510582097494459!",
    "0x1ffffff0f!", "0x80000001.8p-1075!", "0x1.000000000000000000000000000100001p0!",
    "0x1p128!", "-0x1p1024!", "0x1p16384!", "0x1.8p-149!", "0x1.fffffffffffffp-1076!", "-0x1.8p-16445!",
    " -0x.000p+42!", " +0X.p23!", "\t-0x000.000000001001p+19!",
};
_Static_assert(sizeof cases == sizeof text, "case names and text differ in count");
static wchar_t wide[sizeof text/sizeof *text][128];
static volatile float f_sink;
static volatile double d_sink;
static volatile long double l_sink;

static void observations(void)
{
    static const int modes[] = {FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO};
    for (unsigned entry=0; entry<6; ++entry) for (unsigned input=0; input<sizeof text/sizeof *text; ++input) {
        for (unsigned m=0; m<4; ++m) {
            if (fesetround(modes[m]) || feclearexcept(FE_ALL_EXCEPT)) exit(2);
            errno=91;
            unsigned char bytes[16]={0};
            char *end;
            wchar_t *wend;
            unsigned length;
            if (entry==0 || entry==3) {
                float v=entry==0 ? strtof(text[input],&end) : wcstof(wide[input],&wend);
                length=sizeof v; memcpy(bytes,&v,length);
            } else if (entry==1 || entry==4) {
                double v=entry==1 ? strtod(text[input],&end) : wcstod(wide[input],&wend);
                length=sizeof v; memcpy(bytes,&v,length);
            } else {
                long double v=entry==2 ? strtold(text[input],&end) : wcstold(wide[input],&wend);
                length=LDBL_MANT_DIG==64 ? 10 : sizeof v; memcpy(bytes,&v,length);
            }
            int e=errno, flags=fetestexcept(FE_ALL_EXCEPT);
            ptrdiff_t used=entry<3 ? end-text[input] : wend-wide[input];
            printf("%s/%s/%u %td %d %x ", names[entry], cases[input], m, used, e, flags);
            for (unsigned i=0;i<length;++i) printf("%02x", bytes[i]);
            puts("");
        }
    }
}

static uint64_t now(void)
{
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC_RAW, &ts)) exit(3);
    return (uint64_t)ts.tv_sec*1000000000u + ts.tv_nsec;
}
#define LOOPS(X) \
    case 0: X(f_sink=strtof(s,&end)); break; \
    case 1: X(d_sink=strtod(s,&end)); break; \
    case 2: X(l_sink=strtold(s,&end)); break; \
    case 3: X(f_sink=wcstof(w,&wend)); break; \
    case 4: X(d_sink=wcstod(w,&wend)); break; \
    case 5: X(l_sink=wcstold(w,&wend)); break;

static void timing_grid(void) {
    static const char digits[]="1abcDeF012345678";
    for (unsigned entry=0;entry<6;++entry) for (unsigned n=1;n<=16;++n) for (unsigned shape=0;shape<4;++shape) {
        char buf[30], *p=buf;
        wchar_t wbuf[30];
        *p++='0'; *p++='x';
        for (unsigned i=0;i<n;++i) {
            if ((shape&1) && i==n/2) *p++='.';
            *p++=digits[i];
        }
        if (shape&2) {*p++='p'; *p++='-'; *p++='9';}
        *p++='!'; *p=0;
        const char *s=buf; const wchar_t *w=wbuf;
        for (unsigned i=0;i<=(unsigned)(p-buf);++i) wbuf[i]=(unsigned char)buf[i];
        char *end=NULL; wchar_t *wend=NULL;
        uint64_t start=now();
#define REPEAT(statement) for (unsigned i=0;i<16384;++i) { statement; }
        switch(entry) { LOOPS(REPEAT) }
#undef REPEAT
        uint64_t elapsed=now()-start;
        if (entry<3 ? !end || *end!='!' : !wend || *wend!=L'!') exit(4);
        printf("%s/grid-%u-%u %llu 16384\n", names[entry],n,shape,(unsigned long long)elapsed);
    }
}

static void timing(int decimal_only)
{
    const unsigned order[]={0, 1, 2, 3, 4, 8, 9, 5, 6, 7, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21};
    for (unsigned entry=0;entry<6;++entry) for (unsigned j=0;j<sizeof order/sizeof *order;++j) {
        unsigned input=order[j], n=input==2 || input==9 ? 32768 : 65536;
        if (decimal_only && input != 8 && input != 9) continue;
        const char *s=text[input]; const wchar_t *w=wide[input];
        char *end=NULL; wchar_t *wend=NULL;
        uint64_t start=now();
#define REPEAT(statement) for (unsigned i=0;i<n;++i) { statement; }
        switch(entry) { LOOPS(REPEAT) }
#undef REPEAT
        uint64_t elapsed=now()-start;
        int terminal=input==7 ? 'p' : input==20 ? 'X' : '!';
        if (entry<3 ? !end || *end!=terminal : !wend || *wend!=terminal) exit(4);
        printf("%s/%s %llu %u\n", names[entry],cases[input],(unsigned long long)elapsed,n);
    }
}

enum { SAMPLES=1536 };
static volatile sig_atomic_t hits;
static volatile uintptr_t pc[SAMPLES];
static void sample(int sig, siginfo_t *info, void *opaque)
{
    (void)sig; (void)info;
    if (hits==SAMPLES) return;
    ucontext_t *u=opaque;
#if defined(__x86_64__)
    pc[hits++]=u->uc_mcontext.gregs[REG_RIP];
#else
    pc[hits++]=u->uc_mcontext.pc;
#endif
}

static int profile(unsigned entry,unsigned input)
{
    struct sigaction sa={.sa_sigaction=sample,.sa_flags=SA_SIGINFO};
    if (sigemptyset(&sa.sa_mask) || sigaction(SIGPROF,&sa,0)) return 5;
    struct itimerval tick={{0,500},{0,500}}, stop={{0,0},{0,0}};
    const char *s=text[input]; const wchar_t *w=wide[input];
    char *end; wchar_t *wend;
    if (setitimer(ITIMER_PROF,&tick,0)) return 6;
#define REPEAT(statement) while (hits<SAMPLES) { statement; }
    switch(entry) { LOOPS(REPEAT) }
#undef REPEAT
    if (setitimer(ITIMER_PROF,&stop,0)) return 7;
    return write(1,(const void *)pc,sizeof pc)!=sizeof pc;
}

int main(int argc,char **argv)
{
    for (unsigned j=0;j<sizeof text/sizeof *text;++j) {
        if (mbstowcs(wide[j],text[j],sizeof wide[j]/sizeof *wide[j]) == (size_t)-1) return 8;
    }
    if (argc==3) return profile(atoi(argv[1]),atoi(argv[2]));
    if (argc==2) {
        timing(!strcmp(argv[1],"decimal"));
        if (!strcmp(argv[1],"grid")) timing_grid();
    } else observations();
    return 0;
}
