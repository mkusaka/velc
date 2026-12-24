#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/time.h>
#include <sys/utsname.h>
#include <time.h>
#include <unistd.h>

#define CHECK(x, code) do { if (!(x)) return code; } while (0)
static volatile sig_atomic_t alarms;
static void on_alarm(int code) { if (code==SIGALRM) alarms=1; }
_Static_assert(sizeof(struct utsname)==390,"uts record");
_Static_assert(sizeof(struct itimerval)==32,"interval record");
_Static_assert(offsetof(struct utsname,nodename)==65,"host");
_Static_assert(offsetof(struct utsname,domainname)==325,"domain");
int main(void) {
    struct utsname id;
    CHECK(uname(&id)==0,1);
    CHECK(!strcmp(id.sysname,"Linux") && !strcmp(id.machine,"x86_64"),2);
    char *p=mmap(NULL,8192,PROT_READ|PROT_WRITE,MAP_SHARED|MAP_ANONYMOUS,-1,0);
    CHECK(p!=MAP_FAILED && !mprotect(p+4096,4096,PROT_NONE),3);
    size_t host=strlen(id.nodename), domain=strlen(id.domainname);
    CHECK(host<65 && domain<65,4);
    for(size_t n=0;n<=90;n++){
        char *edge=p+4096-n;
        memset(edge,0x5b,n);
        errno=0;
        CHECK(gethostname(edge,n)==0 && errno==0,5);
        if(n) {
            size_t used=host<n?host:n-1;
            CHECK(!memcmp(id.nodename,edge,used) && !edge[used],6);
            for(size_t j=used+1;j<n;j++)CHECK(edge[j]==0x5b,7);
        }
        memset(edge,0x6c,n);
        errno=0;
        int rc=getdomainname(edge,n);
        if(n<=domain){
            CHECK(rc==-1 && errno==EINVAL,8);
            for(size_t j=0;j<n;j++)CHECK(edge[j]==0x6c,9);
        } else {
            CHECK(!rc && !errno && !memcmp(edge,id.domainname,domain+1),10);
            for(size_t j=domain+1;j<n;j++)CHECK(edge[j]==0x6c,11);
        }
    }
    CHECK(!munmap(p,8192),12);
    struct timespec ts={123,456};
    CHECK(!timespec_get(&ts,0) && ts.tv_sec==123 && ts.tv_nsec==456,13);
    CHECK(timespec_get(&ts,TIME_UTC)==TIME_UTC && ts.tv_nsec>=0 && ts.tv_nsec<1000000000,14);
    /* Both the clock and the nanosecond argument are invalid.  This never
       issues a request against the realtime clock. */
    ts.tv_nsec=-1;
    CHECK(clock_settime(INT_MAX,&ts)==-1,15);
    errno=0;
    CHECK(sleep(0)==0 && usleep(1)==0 && !errno,16);
    struct itimerval off={{0,0},{0,0}}, old;
    CHECK(!setitimer(ITIMER_REAL,&off,&old),17);
    CHECK(!getitimer(ITIMER_REAL,&old) && !old.it_value.tv_sec && !old.it_value.tv_usec,18);
    errno=0;
    CHECK(getitimer(9,&old)==-1 && errno==EINVAL,19);
    CHECK(alarm(10)==0,20);
    CHECK(alarm(0)==10,21);
    CHECK(signal(SIGALRM,on_alarm)!=SIG_ERR,22);
    CHECK(ualarm(50000,0)==0,23);
    errno=0;
    unsigned left=sleep(2);
    CHECK(alarms==1 && left<2 && errno==EINTR,24);
    alarms=0;
    CHECK(ualarm(50000,0)==0,25);
    errno=0;
    CHECK(usleep(1200000)==-1 && alarms==1 && errno==EINTR,26);
    CHECK(alarm(0)==0,27);
    puts("native UTS and interval timers: 182 guarded fields and process-local delivery");
    return 0;
}
