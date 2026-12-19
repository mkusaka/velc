#define _GNU_SOURCE
#include <time.h>
#include <limits.h>
#include <stdint.h>
#include <stdlib.h>
#include <stddef.h>
#include <errno.h>
#include <string.h>
#include <unistd.h>
#include <stdio.h>

_Static_assert(sizeof(struct tm)==56 && _Alignof(struct tm)==8, "LP64 tm");
_Static_assert(offsetof(struct tm,tm_gmtoff)==40 && offsetof(struct tm,tm_zone)==48, "LP64 extension fields");
static uint64_t true_result=0x7183d1bd3212f72aULL;
static uint64_t random_state=0x281feee3f9891c7aULL;
static size_t cases=0;
static int emit_records;
static uint64_t record_buffer[8192];
static size_t used;
static void flush_records(void) {
    const unsigned char *p=(const void*)record_buffer;
    size_t rest=used*sizeof(record_buffer[0]);
    while (rest) {
        ssize_t n=write(1,p,rest);
        if(n<=0) _Exit(79);
        p+=n;rest-=n;
    }
    used=0;
}
static uint64_t next(void) {
    random_state ^= random_state<<13; random_state ^= random_state>>7;
    random_state ^= random_state<<17; return random_state;
}
static void put(uint64_t n) {
    if (emit_records) {
        record_buffer[used++]=n;
        if(used==sizeof(record_buffer)/sizeof(record_buffer[0])) flush_records();
    }
    true_result ^= n;
    true_result *= 0x100000001b3ULL;
}
static void tm_dump(const struct tm *a) {
    put(a->tm_sec);put(a->tm_min);put(a->tm_hour);put(a->tm_mday);put(a->tm_mon);
    put(a->tm_year);put(a->tm_wday);put(a->tm_yday);put(a->tm_isdst);put(a->tm_gmtoff);
    if (!a->tm_zone) {_Exit(80);}
    for (const char *s=a->tm_zone;*s;s++) put((unsigned char)*s);
}
static void stamp(time_t t) {
    struct tm out;
    errno=EBUSY;
    struct tm *res=gmtime_r(&t,&out);
    int err=errno;
    put(res!=NULL);put(err);cases++;
    if (!res) return;
    if (res!=&out) _Exit(81);
    tm_dump(&out);
    struct tm *global=gmtime(&t);
    if(!global) _Exit(82);
    tm_dump(global);
    struct tm reverse=out;
    time_t back=timegm(&reverse);
    put(back);
    if (back!=t) _Exit(83);
    if (out.tm_year>=-2899 && out.tm_year<=8099) {
        unsigned char b[32];
        memset(b,0xb6,sizeof b);
        if (asctime_r(&out,(char*)b+3)!=(char*)b+3) _Exit(84);
        const char *r=asctime(&out);
        if(!r || strcmp((char*)b+3,r)) _Exit(85);
        for(size_t i=0;i<sizeof b;i++) put(b[i]);
    }
}
static void normalize(struct tm in) {
    errno=EDOM;
    time_t t=timegm(&in);
    int err=errno;
    put(t);put(err);
    if (err!=EOVERFLOW) tm_dump(&in);
    cases++;
}
int main(int argc,char **argv) {
    (void)argv;
    emit_records=argc>1;
    const time_t fixed[]={LLONG_MIN,LLONG_MAX,-67800000000000000LL,67800000000000000LL,
      -2208988800LL,-62167219200LL,-62135596800LL,-1,0,1,59,60,3599,3600,86399,86400,
      951782400,951868800,2147483647,2147483648LL,253402300799LL,253402300800LL};
    for(size_t i=0;i<sizeof fixed/sizeof fixed[0];i++) stamp(fixed[i]);
    for (time_t day=0;day<146097;day++) stamp(day*86400+86399);
    for (time_t day=-146097;day<0;day++) stamp(day*86400);
    for (unsigned i=0;i<20000;i++) {
        stamp((int64_t)(next()%135800000000000000ULL)-67900000000000000LL);
        struct tm t={.tm_sec=(int)next(),.tm_min=(int)next(),.tm_hour=(int)next(),.tm_mday=(int)next(),.tm_mon=(int)next(),.tm_year=(int)next()};
        normalize(t);
    }
    if(emit_records) flush_records();
    char hex[17]; hex[16]='\n';
    for(int i=15;i>=0;i--) {hex[i]="0123456789abcdef"[true_result&15];true_result>>=4;}
    if(write(1,hex,17)!=17) return 92;
    return cases==332216 ? 31 : 93;
}
