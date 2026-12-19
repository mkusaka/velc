#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <signal.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <string.h>
#include <sys/wait.h>
static int status(int x,int wanted){return x!=-1&&WIFEXITED(x)&&WEXITSTATUS(x)==wanted;}
int main(void){
 char b[64];
 close(3);
 FILE *r=popen("printf '%s\\n' local-fixture; exit 7","r");
 if(!r||fileno(r)!=3||fcntl(3,F_GETFD)!=0)return 1;
 FILE *fdcheck=popen("test ! -e /proc/self/fd/3","rbez");
 if(!fdcheck||fcntl(fileno(fdcheck),F_GETFD)!=FD_CLOEXEC||!status(pclose(fdcheck),0))return 2;
 if(!fgets(b,sizeof b,r)||strcmp(b,"local-fixture\n")||!status(pclose(r),7))return 3;
 FILE *w=popen("IFS= read -r line && test \"$line\" = expected","we");
 if(!w||fputs("expected\n",w)<0||!status(pclose(w),0))return 4;
 errno=0;
 if(popen("exit 0","x")||errno!=EINVAL)return 5;
 struct sigaction before,after;
 sigset_t old,mask;
 if(sigaction(SIGINT,0,&before)||sigprocmask(SIG_SETMASK,0,&old))return 6;
 if(!system(0)||!status(system("exit 12"),12)||!status(system("command_that_does_not_exist_velopen_714 >/dev/null 2>&1"),127))return 7;
 if(sigaction(SIGINT,0,&after)||sigprocmask(SIG_SETMASK,0,&mask)||before.sa_handler!=after.sa_handler)return 8;
 for(int i=1;i<32;i++)if(sigismember(&old,i)!=sigismember(&mask,i))return 9;
 FILE *released=popen("exit 4","r+z");
 if(!released)return 10;
 int released_fd=fileno(released);
 if(fclose(released)||fcntl(released_fd,F_GETFD)!=-1||errno!=EBADF)return 11;
 int raw;
 if(waitpid(-1,&raw,0)<=0||!status(raw,4))return 12;
 puts("popen pipes, descriptor exclusion, child status and system restoration PASS");
 return 0;
}
