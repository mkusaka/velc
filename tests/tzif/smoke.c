#define _GNU_SOURCE
#include <time.h>
#include <stdint.h>
#include <stddef.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include <limits.h>

_Static_assert(sizeof(struct stat)==144 && offsetof(struct stat,st_mode)==24,"LP64 stat");
_Static_assert(sizeof(struct tm)==56 && _Alignof(struct tm)==8,"LP64 tm");
static uint64_t record[2048];
static unsigned cursor;
static void flush(void){
    const char *q=(const void*)record;
    size_t left=cursor*sizeof(uint64_t);
    while(left){ssize_t n=write(1,q,left);if(n<=0)_Exit(80);q+=n;left-=n;}
    cursor=0;
}
static void put(uint64_t n){record[cursor++]=n;if(cursor==2048)flush();}
static void name(const char *s){
    if(!s){put(0xBAD010);return;}
    while(*s)put((unsigned char)*s++);
    put(0);
}
static void fields(const struct tm *v){
    put(v->tm_sec);put(v->tm_min);put(v->tm_hour);put(v->tm_mday);put(v->tm_mon);
    put(v->tm_year);put(v->tm_wday);put(v->tm_yday);put(v->tm_isdst);put(v->tm_gmtoff);name(v->tm_zone);
}
static void one(time_t t,int reversals){
    struct tm v;
    errno=EBUSY;
    struct tm *r=localtime_r(&t,&v);
    int err=errno;
    put(t);put(err);put(r!=NULL);
    if(!r)return;
    if(r!=&v)_Exit(83);
    fields(&v);
    if(t>=-2208988800LL && t<=4102444800LL){
        char b[26];
        if(ctime_r(&t,b)!=b)_Exit(84);
        name(b);
    }
    if(reversals){
        for(int i=-1;i<2;i++){
            struct tm a=v;
            a.tm_isdst=i;
            errno=EDOM;
            time_t n=mktime(&a);
            int e=errno;
            put(i);put(n);put(e);
            if(e!=EOVERFLOW)fields(&a);
        }
    }
}
static void wall(int year,int mon,int mday,int hour,int minute,int adjustment){
    for(int i=-1;i<2;i++){
        struct tm a={.tm_year=year-1900,.tm_mon=mon-1,.tm_mday=mday,.tm_hour=hour,.tm_min=minute,
            .tm_sec=adjustment,.tm_isdst=i};
        errno=EAGAIN;
        time_t n=mktime(&a);
        put(n);put(errno);
        if(errno!=EOVERFLOW)fields(&a);
    }
}
static void profile(void){
    tzset();put(daylight);put(timezone);name(tzname[0]);name(tzname[1]);
    const time_t special[]={LLONG_MIN, LLONG_MAX, -2208988800LL,-2147483649LL,-1,0,1,
        946684800,1710053999,1710054000,1710054001,1730613599,1730613600,1730613601,
        2147483647,2147483648LL,2524608000LL};
    for(unsigned i=0;i<sizeof special/sizeof special[0];i++)one(special[i],1);
    for(time_t t=-2208988800LL;t<4102444800LL;t+=1301753)one(t,0);
    for(int offset=-180;offset<=180;offset+=3){
        wall(2024,3,10,2,offset,0);wall(2024,11,3,1,offset,0);
        wall(2024,3,31,2,offset,0);wall(2024,10,27,2,offset,0);
        wall(2024,4,7,2,offset,0);wall(2024,10,6,2,offset,0);
        wall(1969,12,31,23,offset,59);
    }
    for(int year=1880;year<2110;year++)wall(year,14,-3,95,-1120,87);
}
int main(int argc,char **argv){
    const char *posix[]={"EST5EDT,M3.2.0/2,M11.1.0/2", "CET-1CEST,M3.5.0/2,M10.5.0/3",
        "STD0DST-0:30,0/0,365/24","JST-9","UTC0","America/New_York","UTC0"};
    if(argc>=3 && !strcmp(argv[1],"rfc-v1")){
        if(setenv("TZ",argv[2],1))return 87;
        time_t t=0;struct tm x;
        if(!localtime_r(&t,&x)||x.tm_hour!=1||x.tm_gmtoff!=3600||strcmp(x.tm_zone,"FIX"))return 88;
        return 46;
    }
    if(argc>=3 && !strcmp(argv[1],"bad")){
        time_t t=0;struct tm x;
        for(int i=2;i<argc;i++){if(setenv("TZ",argv[i],1))return 80;errno=0;
            // A file that cannot be read gives UTC.
            if(!localtime_r(&t,&x)||x.tm_hour||x.tm_gmtoff||strcmp(x.tm_zone,"UTC")||timezone||daylight)return 81;}
        return 45;
    }
    if(argc>=2&&!strcmp(argv[1],"default")){
        if(unsetenv("TZ"))return 82;
        profile();flush();return 44;
    }
    for(int i=1;i<argc;i++){if(setenv("TZ",argv[i],1))return 84;profile();}
    for(unsigned i=0;i<sizeof(posix)/sizeof(posix[0]);i++){if(setenv("TZ",posix[i],1))return 86;profile();}
    flush();
    return 44;
}
