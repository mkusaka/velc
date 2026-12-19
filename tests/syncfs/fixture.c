#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <sys/mman.h>
#include <unistd.h>
#include <sys/wait.h>
struct B{uint16_t c;uint8_t t,f;uint32_t k;};
struct P{unsigned short n;struct B *b;};
#define RET(k) {0x06,0,0,k}
#define TRAP RET(0x00030000)
#define ALLOW RET(0x7fff0000)
static int guard(int fd,int injected){
 struct B b[]={{0x20,0,0,4},{0x15,1,0,0xc000003e},TRAP,{0x20,0,0,0},
 {0x15,0,1,162},TRAP,{0x15,0,1,74},TRAP,{0x15,0,1,75},TRAP,
 {0x15,0,6,306},{0x20,0,0,16},{0x15,0,1,UINT32_MAX},ALLOW,
 {0x15,0,1,(uint32_t)fd},RET(0x00050000u|(uint32_t)injected),TRAP,ALLOW};
 struct P p={sizeof b/sizeof *b,b};
 return syscall(157L,38L,1L,0L,0L,0L)==0&&syscall(317L,1L,0L,&p)==0;
}
static int run(int injected){
 int fd=memfd_create("velc-fixture-only",MFD_CLOEXEC);
 if(fd<0||!guard(fd,injected))return 77;
 errno=EINTR;
 if(syncfs(-1)!=-1||errno!=EBADF)return 1;
 errno=EINTR;
 int rc=syncfs(fd);
 if(rc!=(injected?-1:0)||errno!=(injected?injected:EINTR)||close(fd))return 2;
 return 0;
}
int main(void){
 for(int i=0;i<2;i++){
   pid_t p=fork();if(p<0)return 1;if(!p)_exit(run(i?EIO:0));
   int w;if(waitpid(p,&w,0)!=p||!WIFEXITED(w)||WEXITSTATUS(w))return 2;
 }
 static const char s[]="syncfs: native EBADF, injected private zero and EIO only\n";
 return write(1,s,sizeof s-1)==(ssize_t)(sizeof s-1)?0:3;
}
