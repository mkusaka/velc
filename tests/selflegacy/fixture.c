#define _GNU_SOURCE
#include <unistd.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <stdint.h>
#include <errno.h>
struct ins {uint16_t code;uint8_t jt,jf;uint32_t k;};
struct prog {unsigned short n;struct ins *p;};
#define ZERO_AT(off) {0x20,0,0,off},{0x15,1,0,0},{0x06,0,0,0x00030000}
static int guard(void) {
 struct ins i[]={
  {0x20,0,0,4},{0x15,1,0,0xc000003e},{0x06,0,0,0x00030000},
  {0x20,0,0,0},{0x15,0,7,12},ZERO_AT(16),ZERO_AT(20),{0x06,0,0,0x7fff0000},
  {0x20,0,0,0},{0x15,0,13,109},ZERO_AT(16),ZERO_AT(20),ZERO_AT(24),ZERO_AT(28),
  {0x06,0,0,0x7fff0000},{0x06,0,0,0x7fff0000}};
 struct prog p={(sizeof i/sizeof *i),i};
 return syscall(157L,38L,1L,0L,0L,0L)==0&&syscall(317L,1L,0L,&p)==0;
}
static int child(void) {
 if(!guard())return 77;
 errno=EINTR;void *before=sbrk(0);
 if(before==NULL||before==(void*)-1||errno!=EINTR)return 2;
 if(brk(before)!=-1||errno!=ENOMEM)return 3;
 const intptr_t nonzero[]={-1,1,INTPTR_MIN,INTPTR_MAX};
 for(unsigned j=0;j<sizeof nonzero/sizeof *nonzero;j++)
   if(sbrk(nonzero[j])!=(void*)-1||errno!=ENOMEM)return 4;
 errno=EAGAIN;
 if(sbrk(0)!=before||errno!=EAGAIN)return 5;
 if(getpgrp()==getpid()||setpgrp()!=0||getpgrp()!=getpid()||errno!=EAGAIN)return 6;
 return 0;
}
int main(void){
 pid_t initial=getpgrp(),p=fork(); if(p<0)return 8;
 if(!p)_exit(child());
 int w;if(waitpid(p,&w,0)!=p||!WIFEXITED(w)||WEXITSTATUS(w)||getpgrp()!=initial)return 9;
 static const char done[]="selflegacy: unchanged break, child-only group, exact errno\n";
 return write(1,done,sizeof(done)-1)==(ssize_t)(sizeof(done)-1)?0:10;
}
