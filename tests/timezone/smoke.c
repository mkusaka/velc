#define _GNU_SOURCE
#include <time.h>
#include <limits.h>
#include <stdint.h>
#include <stddef.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/mman.h>

_Static_assert(sizeof(struct tm)==56 && _Alignof(struct tm)==8,"LP64 tm");
static const char *zones[]={
    "", "UTC", "GMT", "UTC0", "JST-9", "NPT-5:45", "NST3:30",
    "<+0545>-5:45","<+1245>-12:45","<ABC-01>1:02:03","LONGABBREVIATION5",
    "EST5EDT,M3.2.0/2,M11.1.0/2",
    "CET-1CEST,M3.5.0/2,M10.5.0/3", "AEST-10AEDT,M10.1.0,M4.1.0/3",
    "STD2DST1:30,M3.2.1/-1:30,M10.5.6/27:42:11",
    "STD-4DST-6,J60/0,J300/23:59:59",
    "STD0DST,59,299", "STD0DST,60,300", "STD8DST8:30,J31,J335",
    "STD0DST-1,M1.1.0/12,M12.5.6/12",
    "STD-13DST-14,M9.5.0/6,M4.1.0/3",
    "STD0DST,0/0,365/24", "STD0DST,0/-1,1/3", "STD0DST,364/24,2/1",
    "STD-1DST-2,0/0,365/24", "STD1DST-1,J1/0,J365/24",
};
static uint64_t record[1024];
static unsigned cursor;
static void flush(void){
    const char *q=(const void*)record;
    size_t left=cursor*sizeof(uint64_t);
    while(left){ssize_t n=write(1,q,left);if(n<=0)_Exit(80);q+=n;left-=n;}
    cursor=0;
}
static void put(uint64_t n){record[cursor++]=n;if(cursor==1024)flush();}
static void name(const char *s){
    if(!s)_Exit(81);
    while(*s)put((unsigned char)*s++);
    put(0);
}
static void one(time_t t,int print){
    struct tm v;
    errno=EBUSY;
    struct tm *r=localtime_r(&t,&v);int err=errno;
    put(t);put(err);put(r!=NULL);
    if(!r) return;
    if(r!=&v)_Exit(83);
    put(v.tm_sec);put(v.tm_min);put(v.tm_hour);put(v.tm_mday);put(v.tm_mon);
    put(v.tm_year);put(v.tm_wday);put(v.tm_yday);put(v.tm_isdst);put(v.tm_gmtoff);
    name(v.tm_zone);
    if(print && v.tm_year >= -2899 && v.tm_year <= 8099){
        char b[32];memset(b,0xa7,sizeof b);
        if(ctime_r(&t,b+3)!=b+3)_Exit(84);
        char *raw=ctime(&t);
        if(!raw||strcmp(raw,b+3))_Exit(85);
        for(unsigned j=0;j<sizeof b;j++)put((unsigned char)b[j]);
    }
}

static void page_stop(void){
    unsigned char *p=mmap(NULL,16384,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(p==MAP_FAILED||mprotect(p+4096,4096,PROT_NONE)||mprotect(p+12288,4096,PROT_NONE))_Exit(90);
    // Exactly one valid string with its terminator at the accessible end.
    char *env=(char*)p+4088;memcpy(env,"TZ=UTC0",8);
    if(putenv(env))_Exit(91);
    time_t t=0;
    char *end=(char*)p+12288;
    if(ctime_r(&t,end-26)!=end-26)_Exit(92);
    if(memcmp(end-26,"Thu Jan  1 00:00:00 1970\n",25))_Exit(93);
    if(unsetenv("TZ")||munmap(p,16384))_Exit(94);
}

// Text that is not a valid rule is read as far as possible, never refused.
static void unusual(void){
    const char *bad[]={"A1","<+001>5:60",
        "STD0DST,M5.6.0,M1.1.0","STD0DST,J0,J365","STD0DST,366,0","STD0DST,0/168,1"};
    time_t z=0;struct tm v;
    for(unsigned i=0;i<sizeof bad/sizeof bad[0];i++){
        if(setenv("TZ",bad[i],1))_Exit(87);
        errno=0;if(localtime_r(&z,&v)!=&v)_Exit(88);
        put(errno);put(daylight);put(timezone);name(tzname[0]);name(tzname[1]);
        put(v.tm_hour);put(v.tm_mday);put(v.tm_isdst);put(v.tm_gmtoff);name(v.tm_zone);
    }
    flush();
}

int main(int argc,char **argv){
    if(argc>1 && !strcmp(argv[1],"bad")){unusual();return 33;}
    if(argc>1 && !strcmp(argv[1],"leap")){
        if(setenv("TZ","STD0DST-1,M2.5.0/0,M3.1.0/0",1))return 95;
        for(time_t d=-1;d<=1;d++){
            one(951609600+d,0);
            one(952210800+d,0);
        }
        flush();return 34;
    }
    const time_t special[]={LLONG_MIN,LLONG_MAX,-2208988800LL,-1,0,1,946684800,951782400,
        1704067200,1710053999,1710054000,1710054001,1730613599,1730613600,1730613601,
        2135912400,2147483647,2147483648LL};
    for(unsigned i=0;i<sizeof zones/sizeof zones[0];i++){
        if(setenv("TZ",zones[i],1))return 86;
        tzset();put(daylight);put(timezone);name(tzname[0]);name(tzname[1]);
        for(unsigned j=0;j<sizeof special/sizeof special[0];j++)one(special[j],1);
        for(int year=1800;year<=2200;year++){
            struct tm jan={.tm_year=year-1900,.tm_mon=0,.tm_mday=1};
            time_t w=timegm(&jan);
            for(time_t d=-2;d<=2;d++)one(w+d,0);
        }
        for(time_t t=946684800;t<4102444800LL;t+=370771)one(t,0);
        for(time_t t=1709999400;t<1710086400;t+=301)one(t,0);
        for(time_t t=1730570400;t<1730657400;t+=301)one(t,0);
        for(time_t t=-2208988800LL;t<0;t+=227129)one(t,0);
    }
    page_stop();
    flush();return 32;
}
