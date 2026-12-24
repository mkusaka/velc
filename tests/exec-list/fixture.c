#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
#include <errno.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/wait.h>
#include <sys/syscall.h>
#include <sys/stat.h>
#include "calls.h"
/* Only the disposable child acquires the filter. Simulate a missing
   execveat for procfs fallback; no unrelated syscalls are changed. */
struct ins {uint16_t code;uint8_t jt,jf;uint32_t k;};
struct prog {uint16_t len;struct ins *filter;};
static int force_error(int nr,unsigned err){
 struct ins insns[]={{0x20,0,0,0},{0x15,0,1,(uint32_t)nr},{0x06,0,0,0x50000u|err},{0x06,0,0,0x7fff0000u}};
 struct prog p={4,insns};
 return syscall(SYS_prctl,38,1,0,0,0) || syscall(SYS_prctl,22,2,&p,0,0);
}
static int complete(pid_t p,int e){int s=0;return waitpid(p,&s,0)==p&&WIFEXITED(s)&&WEXITSTATUS(s)==e;}
static int replaced(int n,char **v){
 const char*tag=getenv("K");if(!tag||(!strcmp(tag,"explicit")&&getenv("INHERITED_ONLY")))return 101;
 if(strcmp(tag,"explicit")&&strcmp(tag,"inherited"))return 102;
 if(!strcmp(tag,"inherited")&&!getenv("INHERITED_ONLY"))return 103;
 for(int i=0;i<n;i++){char expect[64];snprintf(expect,sizeof expect,"argument-%d",i);if(strcmp(expect,v[i]))return 104;}
 printf("%s %d\n",tag,n);return 0;
}
int main(int ac,char **av){
 if(!strcmp(av[0],"owned-image"))return replaced(ac-1,av+1);
 if(ac==2&&!strcmp(av[1],"map-failure")){char *env[]={"K=explicit",0};if(force_error(SYS_mmap,ENOMEM))return 100;errno=0;return generated(1,31,"/nonexistent-owned-image",env)==-1&&errno==ENOMEM?0:111;}
 if(ac!=3)return 112;
 const char *root=av[1],*path=av[2];char *env[]={"K=explicit",0};
 if(setenv("K","inherited",1)||setenv("INHERITED_ONLY","1",1)||setenv("PATH",root,1))return 113;
 for(int k=0;k<3;k++)for(unsigned i=0;i<sizeof(counts)/sizeof(counts[0]);i++){
  pid_t p=fork();if(p<0)return 114;
  if(!p){generated(k,counts[i],k==2?"owned-runner":path,env);_Exit(115);}
  if(!complete(p,0))return 116;
 }
 if(execl("./missing-owned","unused",(char*)0)!=-1||errno!=ENOENT)return 117;
 if(execle("./missing-owned","unused","a","b","c","d",(char*)0,env)!=-1||errno!=ENOENT)return 118;
 if(execlp("missing-owned","unused",(char*)0)!=-1||errno!=ENOENT)return 119;
 char *args[]={"owned-image","argument-0","argument-1",0};
 for(int legacy=0;legacy<2;legacy++){
  pid_t p=fork();if(p<0)return 120;if(!p){int fd=open(path,O_RDONLY|O_CLOEXEC);if(fd<0)_Exit(121);
   if(legacy&&force_error(SYS_execveat,ENOSYS))_Exit(122);
   fexecve(fd,args,env);_Exit(123);}
  if(!complete(p,0))return 124;
  p=fork();if(p<0)return 125;if(!p){
   if(legacy&&force_error(SYS_execveat,ENOSYS))_Exit(126);
   errno=0;if(fexecve(-1,args,env)!=-1||errno!=EBADF)_Exit(127);
   int fd=open(".",O_RDONLY|O_DIRECTORY);if(fd<0)_Exit(128);
   if(fexecve(fd,args,env)!=-1||errno!=EACCES){_Exit(129);}close(fd);_Exit(0);}
  if(!complete(p,0))return 130;
 }
 return 0;
}
