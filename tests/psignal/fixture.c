#define _GNU_SOURCE 1
#include <signal.h>
#include <stdio.h>
#include <wchar.h>
#include <locale.h>
#include <errno.h>
#include <stddef.h>
#include <unistd.h>
_Static_assert(sizeof(siginfo_t)==128&&offsetof(siginfo_t,si_signo)==0,"pinned signal layout");
int main(int argc,char **argv){
    (void)argv;
    if(argc==2){
        if(close(STDERR_FILENO))return 1;
        errno=123; psignal(SIGINT,"private closed");
        return errno!=EBADF || !ferror(stderr) || fwide(stderr,0)!=0;
    }
    for(int j=0;j<2;j++){
        if(j&&!setlocale(LC_ALL,"C.UTF-8"))return 2;
        for(int i=-1;i<=66;i++){
            errno=95;
            if(i&1) psignal(i, i%3 ? NULL : "");
            else {
                siginfo_t info={0};
                info.si_signo=i;
                info.si_errno=13;
                info.si_code=SI_QUEUE;
                info.si_pid=123;
                info.si_uid=456;
                psiginfo(&info,"synth");
            }
            if(errno!=95||fwide(stderr,0)!=0)return 3;
        }
    }
    if(fwide(stderr,1)<=0)return 4;
    psignal(SIGCHLD,"wide");
    if(fwide(stderr,0)<=0||fputws(L"wide remains\n",stderr)<0)return 5;
    puts("all labels, errno and orientation retained"); return 0;
}
