#define _GNU_SOURCE
#include <errno.h>
#include <sched.h>
#include <stdio.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
#define REQ(x) do {if(!(x)){fprintf(stderr,"scheduler line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static int pop(unsigned b)
{
    int n=0;
    for(;b;b>>=1U)n+=(int)(b&1U);
    return n;
}
static int owned_process(void)
{
    struct { unsigned long pre; struct timespec t; unsigned long post; } ts={46,{0,0},83};
    static const int policies[]={SCHED_OTHER,SCHED_FIFO,SCHED_RR,SCHED_BATCH,SCHED_IDLE,SCHED_DEADLINE};
    cpu_set_t real={0}, bytes={0};
    unsigned char *p=(unsigned char *)&bytes;
    REQ(sched_getaffinity(0,sizeof real,&real)==0);
    errno=70;
    REQ(sched_yield()==0 && errno==70);
    int cpu=sched_getcpu();
    REQ(cpu>=0 && cpu<CPU_SETSIZE && (((unsigned char*)&real)[(unsigned)cpu/8] & (1U<<((unsigned)cpu%8))) && errno==70);
    for(unsigned i=0;i<sizeof policies/sizeof *policies;i++) {
        int rt=policies[i]==SCHED_FIFO || policies[i]==SCHED_RR;
        REQ(sched_get_priority_min(policies[i])==(rt?1:0) && errno==70);
        REQ(sched_get_priority_max(policies[i])==(rt?99:0) && errno==70);
    }
    REQ(sched_get_priority_min(-1)==-1 && errno==EINVAL);
    REQ(sched_get_priority_max(-1)==-1 && errno==EINVAL);
    errno=71;
    REQ(sched_rr_get_interval(0,&ts.t)==0 && errno==71 && ts.pre==46 && ts.post==83 &&
        ts.t.tv_sec>=0 && ts.t.tv_nsec>=0 && ts.t.tv_nsec<1000000000L);
    REQ(sched_rr_get_interval(getpid(),&ts.t)==0 && errno==71);
    ts.t.tv_sec=5678;
    REQ(sched_rr_get_interval(-1,&ts.t)==-1 && errno==EINVAL && ts.t.tv_sec==5678);
    errno=72;
    REQ(CPU_COUNT_S(0,&bytes)==0 && errno==72);
    REQ(CPU_COUNT_S(0,NULL)==0 && errno==72);
    for(unsigned b=0;b<256;b++) {
        p[0]=(unsigned char)b;
        REQ(CPU_COUNT_S(1,&bytes)==pop(b) && errno==72);
    }
    int sofar=0;
    for(unsigned i=0;i<sizeof bytes;i++) {
        p[i]=(unsigned char)(7*i+33);
        sofar+=pop(p[i]);
        REQ(CPU_COUNT_S(i+1,&bytes)==sofar && errno==72);
    }
    REQ(CPU_COUNT(&bytes)==sofar && errno==72);
    return 0;
}
int main(void)
{
    pid_t pid=fork();
    int status;
    REQ(pid>=0);
    if(pid==0) _exit(owned_process());
    REQ(waitpid(pid,&status,0)==pid && WIFEXITED(status) && WEXITSTATUS(status)==0);
    puts("native scheduler read-only child and CPU mask count passed");
    return 95;
}
