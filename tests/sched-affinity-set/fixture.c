#define _GNU_SOURCE
#include <sched.h>
#include <stdint.h>
#include <errno.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
struct I{uint16_t c;uint8_t t,f;uint32_t k;};
struct P{unsigned short n;struct I*p;};
#define RET(n) {6,0,0,n}
#define TRAP RET(0x30000)
#define ALLOW RET(0x7fff0000)
#define CHECK(off,val) {0x20,0,0,off},{0x15,1,0,val},TRAP
static int guard(int synthetic, uintptr_t ptr) {
 struct I f[]={{0x20,0,0,4},{0x15,1,0,0xc000003e},TRAP,{0x20,0,0,0},
  {0x15,0,19,203},CHECK(16,0),CHECK(20,0),CHECK(24,synthetic?5:(uint32_t)sizeof(cpu_set_t)),
  CHECK(28,synthetic?1:0),CHECK(32,(uint32_t)ptr),CHECK(36,(uint32_t)(ptr>>32)),
  RET(synthetic?0x50000u|EIO:0x7fff0000u),ALLOW};
 struct P p={sizeof f/sizeof *f,f};
 return syscall(157L,38L,1L,0L,0L,0L)==0&&syscall(317L,1L,0L,&p)==0;
}
static int test(int synthetic){
 cpu_set_t before,after;
 if(sched_getaffinity(0,sizeof before,&before))return 1;
 if(!guard(synthetic,(uintptr_t)&before))return 77;
 errno=EBUSY;
 int r=sched_setaffinity(0,synthetic?UINT64_C(4294967301):sizeof before,&before);
 if(synthetic){if(r!=-1||errno!=EIO)return 2;}
 else if (r==-1&&(errno==EPERM||errno==ENOSYS))return 77;
 else if(r||errno!=EBUSY)return 3;
 if(sched_getaffinity(0,sizeof after,&after)||memcmp(&after,&before,sizeof before))return 4;
 return 0;
}
int main(void){
 for(int i=0;i<2;i++){
  pid_t p=fork();if(p<0)return 8;if(!p)_exit(test(i));
  int w;if(waitpid(p,&w,0)!=p||!WIFEXITED(w))return 9;
  if(WEXITSTATUS(w))return WEXITSTATUS(w);
 }
 static const char s[]="sched_setaffinity: own unchanged mask; full-width length and EIO injection\n";
 return write(1,s,sizeof s-1)==(ssize_t)(sizeof s-1)?0:10;
}
