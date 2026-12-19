#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <unistd.h>
#include <sys/mman.h>
#include <sys/wait.h>
struct I{uint16_t c;uint8_t t,f;uint32_t k;};
struct P{unsigned short n;struct I*p;};
#define RET(n) {6,0,0,n}
#define TRAP RET(0x30000)
#define ALLOW RET(0x7fff0000)
static int guard(void){
 struct I f[]={{0x20,0,0,4},{0x15,1,0,0xc000003e},TRAP,{0x20,0,0,0},
 {0x15,0,7,151},{0x20,0,0,16},{0x15,4,0,0},{0x15,3,0,MCL_CURRENT|MCL_ONFAULT},
 {0x15,0,1,MCL_FUTURE},RET(0x50000|EIO),TRAP,ALLOW,ALLOW};
 struct P p={sizeof f/sizeof *f,f};
 return syscall(157L,38L,1L,0L,0L,0L)==0&&syscall(317L,1L,0L,&p)==0;
}
static int child(void){
 volatile unsigned char *p=mmap(NULL,4096,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(p==MAP_FAILED||!guard())return 77;
 *p=63;
 errno=EBUSY;if(mlockall(0)!=-1||errno!=EINVAL)return 1;
 errno=EBUSY;if(mlockall(MCL_FUTURE)!=-1||errno!=EIO)return 2;
 errno=EBUSY;
 if(mlockall(MCL_CURRENT|MCL_ONFAULT)){
   if(errno==EPERM||errno==ENOMEM||errno==ENOSYS||errno==EAGAIN)return 76;
   return 3;
 }
 if(errno!=EBUSY||*p!=63||munlockall()||errno!=EBUSY||munmap((void*)p,4096))return 4;
 return 0;
}
int main(void){
 pid_t p=fork();if(p<0)return 12;if(!p)_exit(child());
 int w;if(waitpid(p,&w,0)!=p||!WIFEXITED(w))return 13;
 int rc=WEXITSTATUS(w);if(rc!=0&&rc!=76)return rc;
 static const char yes[]="vm lock: native invalid and child-only current/onfault lock+unlock, injected EIO\n";
 static const char no[]="vm lock: native invalid; live lock unavailable, injected EIO only\n";
 return (rc?write(1,no,sizeof no-1):write(1,yes,sizeof yes-1))<0?14:0;
}
