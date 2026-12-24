#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>
/* Deliberately not provided by a public SDK header. */
extern int __month_to_secs(int,int);
extern long long __year_to_secs(long long,int *);
static uint64_t digest=UINT64_C(0xcbf29ce484222325);
static void feed(uint64_t n) { digest=(digest^n)*UINT64_C(0x100000001b3); }
static long long divfloor(long long n,long long d) { return n/d-(n%d<0); }
static int fit(long long n) {return INT_MIN<=n && n<=INT_MAX;}
static int domain(long long t,int leap) {
    long long cycles=divfloor(t-100,400), r=t-100-400*cycles;
    long long a=97*cycles,b=a+24*(r/100),d=b-leap;
    return fit(a)&&fit(b)&&fit(d)&&fit(d+(r%100)/4);
}
static int year(long long t) {
    long long abs=t+1900, prev=abs-1;
    int want=abs%4==0&&(abs%100!=0||abs%400==0);
    if(!domain(t,want))return 0; /* Never call pinned C outside its signed-int domain. */
    int v=-9;
    errno=EDOM;
    long long r=__year_to_secs(t,&v);
    long long d=365*prev+divfloor(prev,4)-divfloor(prev,100)+divfloor(prev,400)-719162;
    if(errno!=EDOM||v!=want||r!=d*86400||__year_to_secs(t,0)!=r||errno!=EDOM)return 1;
    if(t>=INT_MIN && t<=INT_MAX && t%7==0){
        for(int m=0;m<12;m++){
            struct tm tm={.tm_year=(int)t,.tm_mon=m,.tm_mday=1};
            if(timegm(&tm)!=r+__month_to_secs(m,v)||tm.tm_year!=t||tm.tm_mon!=m)return 2;
        }
    }
    feed((uint64_t)r);feed((unsigned)v);return 0;
}
int main(void) {
    const int days[]={31,28,31,30,31,30,31,31,30,31,30,31};
    const int flags[]={INT_MIN,-1,0,1,INT_MAX};
    for(unsigned j=0;j<sizeof flags/sizeof *flags;j++){
        int sum=0;
        for(int m=0;m<12;m++){
            errno=EDOM;
            int got=__month_to_secs(m,flags[j]);
            if(got!=86400*sum||errno!=EDOM)return 3;
            feed((unsigned)got);
            sum+=days[m]+(m==1&&flags[j]!=0);
        }
    }
    for(long long y=-9600;y<=9600;y++)if(year(y))return 4;
    const long long edges[]={INT_MIN,INT_MAX,-8855600000LL,8855600000LL,-8855602400LL,8855602400LL,-400,0,70,100,200,500};
    for(unsigned j=0;j<sizeof edges/sizeof *edges;j++){
        for(int delta=-800;delta<=800;delta++)if(year(edges[j]+delta))return 5;
    }
    uint64_t x=UINT64_C(0xa23502368454410f);
    for(int i=0;i<9600;i++){
        x^=x<<13;x^=x>>7;x^=x<<17;
        if(year((long long)(x%UINT64_C(17720000001))-8860000000LL))return 6;
    }
    printf("%016llx\n",(unsigned long long)digest);
    return 0;
}
