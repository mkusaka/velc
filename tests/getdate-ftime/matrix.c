#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/timeb.h>
#include <time.h>
static unsigned row;
static void check(int ok){if(!ok){fprintf(stderr,"date/time row %u failed\n",row);exit(77);}}
static void path(const char *p){check(p?setenv("DATEMSK",p,1)==0:unsetenv("DATEMSK")==0);}
static struct tm *date(const char *p,const char *text,int want){
    path(p); getdate_err=97;errno=173;
    struct tm *t=getdate(text);
    check(getdate_err==want && (!!t==(want==97)));
    printf("%d:%d:",getdate_err,errno);
    if(t)printf("%d:%d:%d:%d:%d:%d:%d:%d:%d:%ld:%d",t->tm_sec,t->tm_min,t->tm_hour,
        t->tm_mday,t->tm_mon,t->tm_year,t->tm_wday,t->tm_yday,t->tm_isdst,
        t->tm_gmtoff,t->tm_zone==NULL);
    puts("");++row;return t;
}
static void calendar(void){
    const char *names[]={"C","POSIX","C.UTF-8"};
    struct tm *first=NULL;
    for(unsigned i=0;i<3;i++){
        locale_t loc=newlocale(LC_ALL_MASK,names[i],(locale_t)0);check(loc!=0);
        locale_t prev=uselocale(loc);check(prev!=0);
        date(NULL,"2024-02-29",1);
        date("missing","2024-02-29",2);
        date("directory","2024-02-29",5);
        date("bad","2024-02-29tail",7);
        struct tm *x=date("iso","2024-02-29",97);
        check(x->tm_year==124 && x->tm_mon==1 && x->tm_mday==29);
        if(first)check(first==x);else first=x;
        x=date("times","17:09:11",97);
        check(x==first && x->tm_year==124 && x->tm_hour==17 && x->tm_min==9 && x->tm_sec==11);
        x=date("full","Monday March 03 2025 19:05 +0545",97);
        check(x==first && x->tm_year==125 && x->tm_mon==2 && x->tm_mday==3
              && x->tm_hour==19 && x->tm_min==5 && x->tm_gmtoff==20700);
        x=date("chunks","2001",97);
        check(x==first && x->tm_year==101);
        x=date("lines","1999-12-31",97);
        check(x==first && x->tm_year==99 && x->tm_mday==31);
        check(uselocale(prev)==loc);freelocale(loc);
    }
}
struct storage { unsigned char before[16]; struct timeb tb; unsigned char after[16]; };
_Static_assert(sizeof(struct timeb)==16 && offsetof(struct timeb,millitm)==8
    && offsetof(struct timeb,timezone)==10 && offsetof(struct timeb,dstflag)==12,"LP64 struct timeb");
static int64_t millis(const struct timespec *t){return t->tv_sec*1000+t->tv_nsec/1000000;}
#ifdef CONTROL
static struct timespec injected;
int __wrap_clock_gettime(clockid_t id, struct timespec *ts){check(id==CLOCK_REALTIME);*ts=injected;return 0;}
int __real_clock_gettime(clockid_t,struct timespec *);
FILE *__real_fopen(const char *,const char *);
FILE *__wrap_fopen(const char *p,const char *mode){
    if(!strcmp(p,"oom")){errno=ENOMEM;return NULL;}
    return __real_fopen(p,mode);
}
#endif
static void ticks(void){
    for(unsigned i=0;i<64;i++){
        struct storage out;
        memset(&out,0xb7,sizeof out);
        struct timespec lo,hi;
#ifdef CONTROL
        static const long ns[]={0,1,999999,1000000,1000001,900001234,999999999};
        injected=(struct timespec){(long)i-32,ns[i%7]};
        lo=hi=injected;
#else
        check(clock_gettime(CLOCK_REALTIME,&lo)==0);
#endif
        errno=91;check(ftime(&out.tb)==0 && errno==91);
#ifndef CONTROL
        check(clock_gettime(CLOCK_REALTIME,&hi)==0);
#endif
        const int64_t found=out.tb.time*1000+out.tb.millitm;
        check(found>=millis(&lo) && found<=millis(&hi) && out.tb.millitm<1000);
        check(out.tb.timezone==0 && out.tb.dstflag==0 && ((unsigned char *)&out.tb)[14]==0xb7
            && ((unsigned char *)&out.tb)[15]==0xb7);
        for(unsigned j=0;j<16;j++)check(out.before[j]==0xb7 && out.after[j]==0xb7);
#ifdef CONTROL
        printf("%ld:%u\n",out.tb.time,(unsigned)out.tb.millitm);
#endif
    }
    puts("64 normalized millisecond/guard records");
}
int main(void){
    calendar();
#ifdef CONTROL
    date("oom","2024-02-29",6);
#endif
    ticks();
    return 0;
}
