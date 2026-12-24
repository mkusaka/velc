#define _POSIX_C_SOURCE 200809L
#include <limits.h>
#include <stdint.h>
#include <errno.h>
#include <fenv.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
static volatile unsigned work;
static const long edges[]={
 LONG_MIN,LONG_MIN+1,LONG_MIN+1023,-9007199254740995L,-9007199254740993L,
 -9007199254740992L,-1,0,1,9007199254740992L,9007199254740993L,
 9007199254740995L,LONG_MAX-1023,LONG_MAX-1,LONG_MAX
};
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static long usec(struct timespec t){return t.tv_sec*1000000+t.tv_nsec/1000;}
static uint64_t step(uint64_t s){
 s^=s<<13;s^=s>>7;s^=s<<17;return s;
}
static uint64_t sum,time_seed;
static int difftime_case(long a,long b){
 uint64_t machine=(uint64_t)a-(uint64_t)b;
 long signed_witness;
 memcpy(&signed_witness,&machine,8);
 feclearexcept(FE_ALL_EXCEPT);
 double got=difftime(a,b);
 int flags=fetestexcept(FE_ALL_EXCEPT);
 volatile long witness=signed_witness;
 feclearexcept(FE_ALL_EXCEPT);
 volatile double ref=witness;
 if(flags!=fetestexcept(FE_ALL_EXCEPT) || got!=ref)return 1;
 uint64_t bits;memcpy(&bits,&got,8);
 sum=(sum^bits^(unsigned)flags)*UINT64_C(0x100000001b3);return 0;
}
int main(void){
 _Static_assert(sizeof(time_t)==8 && sizeof(clock_t)==8 && sizeof(clockid_t)==4 && CLOCKS_PER_SEC==1000000L,"ABI");
 int pid=(int)getpid();clockid_t self=0,byid=0;
 errno=ENOSPC;
 K(clock_getcpuclockid(0,&self)==0 && self==-6 && errno==ENOSPC);
 K(clock_getcpuclockid(pid,&byid)==0 && byid==(clockid_t)((~(uint32_t)pid<<3)|2) && errno==ENOSPC);
 struct timespec a,b,c;
 K(clock_gettime(self,&a)==0);
 clock_t before=clock();
 for(unsigned i=0;i<300000;i++)work=work*31+i;
 clock_t after=clock();
 K(clock_gettime(byid,&b)==0 && clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&c)==0);
 K(before>=usec(a) && after>=before && after<=usec(b) && usec(b)<=usec(c));
 const int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
 sum=UINT64_C(0xcbf29ce484222325);
 for(unsigned r=0;r<sizeof modes/sizeof *modes;r++){
   K(fesetround(modes[r])==0);
   for(unsigned i=0;i<sizeof edges/sizeof *edges;i++)
    for(unsigned j=0;j<sizeof edges/sizeof *edges;j++)K(difftime_case(edges[i],edges[j])==0);
   time_seed=UINT64_C(0xdc850caa21efeb7d);
   for(unsigned i=0;i<4096;i++){
     uint64_t a_=time_seed=step(time_seed),b_=time_seed=step(time_seed);
     long x,y;memcpy(&x,&a_,8);memcpy(&y,&b_,8);
     K(difftime_case(x,y)==0);
   }
 }
 K(fesetround(FE_TONEAREST)==0);
 printf("native self CPU ticks and ID; 17284 directed binary64/status cases %016lx\n",(unsigned long)sum);
 return 72;
}
