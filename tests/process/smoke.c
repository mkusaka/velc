#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
_Static_assert(sizeof(struct rusage)==272 && sizeof(siginfo_t)==128,"ABI");
int main(int argc,char **argv){
 if(argc==2){if(write(1,"child",5)!=5)_exit(79);_exit(37);}
 int fd[2];if(pipe2(fd,O_CLOEXEC))return 70;
 errno=145;pid_t pid=fork();
 if(pid<0||errno!=145)return 71;
 if(pid==0){if(dup2(fd[1],1)!=1)_exit(80);close(fd[0]);close(fd[1]);char *a[]={argv[0],"child",0};execv(argv[0],a);_exit(81);}
 if(close(fd[1]))return 72;
 char data[5];if(read(fd[0],data,5)!=5||memcmp(data,"child",5)||close(fd[0]))return 73;
 siginfo_t info={0};if(waitid(P_PID,pid,&info,WEXITED|WNOWAIT)||info.si_pid!=pid||info.si_status!=37||info.si_code!=CLD_EXITED)return 74;
 int status;struct rusage u;
 if(wait4(pid,&status,0,&u)!=pid||!WIFEXITED(status)||WEXITSTATUS(status)!=37)return 75;
 if(waitpid(pid,&status,WNOHANG)!=-1||errno!=ECHILD)return 76;
 pid=_Fork();if(pid<0)return 77;
 if(pid==0){char *a[]={"none",0};if(execve("/proc/self/velc-no-fixture",a,0)!=-1||errno!=ENOENT)_exit(82);_exit(38);}
 if(wait(&status)!=pid||!WIFEXITED(status)||WEXITSTATUS(status)!=38)return 78;
 return 39;
}
