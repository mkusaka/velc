#define _GNU_SOURCE
#include <unistd.h>
#include <signal.h>
#include <sys/wait.h>
#include <stdint.h>
#include <limits.h>
#include <errno.h>
struct I{uint16_t c;uint8_t t,f;uint32_t k;};
struct P{unsigned short n;struct I*p;};
#define RET(n) {6,0,0,n}
#define TRAP RET(0x30000)
#define ALLOW RET(0x7fff0000)
#define DENY(n) {0x15,0,1,n},TRAP
static int guard(int pgid){
 struct I f[]={{0x20,0,0,4},{0x15,1,0,0xc000003e},TRAP,{0x20,0,0,0},
 DENY(200),DENY(234),DENY(129),DENY(297),DENY(424),
 {0x15,0,7,62},{0x20,0,0,24},{0x15,1,0,0},TRAP,
 {0x20,0,0,16},{0x15,2,0,0},{0x15,1,0,(uint32_t)-pgid},TRAP,ALLOW};
 struct P p={sizeof f/sizeof *f,f};
 return syscall(157L,38L,1L,0L,0L,0L)==0&&syscall(317L,1L,0L,&p)==0;
}
static int child(void){
 int n=getpid();
 if(n<=1||setsid()!=n||getsid(0)!=n||getpgrp()!=n||getuid()!=geteuid())return 1;
 if(!guard(n))return 77;
 errno=EBUSY;if(killpg(n,0)||errno!=EBUSY||killpg(0,0)||errno!=EBUSY)return 2;
 if(killpg(-1,0)!=-1||errno!=EINVAL)return 3;
 errno=EBUSY;if(killpg(INT_MIN,0)!=-1||errno!=EINVAL)return 4;
 return 0;
}
int main(void){
 int p=fork(),w;if(p<0)return 11;if(!p)_exit(child());
 if(waitpid(p,&w,0)!=p||!WIFEXITED(w)||WEXITSTATUS(w))return 12;
 static const char s[]="killpg: only signal zero, child-only own new group, negatives rejected\n";
 return write(1,s,sizeof s-1)==(ssize_t)(sizeof s-1)?0:13;
}
