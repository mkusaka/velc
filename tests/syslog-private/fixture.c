#define _GNU_SOURCE 1
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <syslog.h>
#include <time.h>
#include <unistd.h>

#define C(p) do { if (!(p)) { dprintf(1, "FAIL line %d errno %d\n",__LINE__,errno); _Exit(95); } } while(0)
static int pair[2], cons[2], errpipe[2], fallback_pipe;
static int sockets, connects, sends, opens, failure;
static size_t sent_size;
int __wrap_socket(int domain,int type,int protocol){
    C(domain==AF_UNIX && type==(SOCK_DGRAM|SOCK_CLOEXEC) && protocol==0);
    sockets++;return fcntl(pair[1],F_DUPFD_CLOEXEC,3);
}
int __wrap_connect(int fd,const struct sockaddr *a,socklen_t len){
    static const unsigned char path[9]="/dev/log";
    C(fd>=0 && len==12 && a->sa_family==AF_UNIX && !memcmp(a->sa_data,path,9));
    connects++; return 0;
}
ssize_t __wrap_send(int fd,const void *buf,size_t n,int flags){
    C(fd>=0 && n>0 && n<=1024 && flags==0);
    ++sends;sent_size=n;
    if(failure){int e=failure;failure=0;errno=e;return -1;}
    return write(fd,buf,n);
}
int __wrap_open(const char *p,int flags,...){
    C(!strcmp(p,"/dev/console") && flags==(O_WRONLY|O_NOCTTY|O_CLOEXEC));
    ++opens;return fcntl(cons[1],F_DUPFD_CLOEXEC,3);
}
time_t __wrap_time(time_t *out){if(out)*out=0;return 0;}
pid_t __wrap_getpid(void){return 2468;}

#include "guard.h"
static void vmsg(int prio,const char *fmt,...){
    va_list a;va_start(a,fmt);vsyslog(prio,fmt,a);va_end(a);
}
static void read_exact(int fd,const char *expected){
    C(fcntl(fd,F_SETFL,O_NONBLOCK)==0);
    size_t len=strlen(expected), used=0; char out[1024];
    C(len<=sizeof(out));
    while(used<len){
        ssize_t got=read(fd,out+used, sizeof(out)-used);
        C(got>0 && (size_t)got<=len-used);
        used+=(size_t)got;
    }
    C(used==len && !memcmp(out,expected,len));
}
int main(void){
    if(socketpair(AF_UNIX,SOCK_DGRAM|SOCK_CLOEXEC,0,pair)<0) {
        C(errno==EPERM || errno==EACCES || errno==EAFNOSUPPORT || errno==ENOSYS);
        C(pipe2(pair,O_CLOEXEC)==0); fallback_pipe=1;
    }
    C(pipe2(cons,O_CLOEXEC)==0 && pipe2(errpipe,O_CLOEXEC)==0);
    C(dup2(errpipe[1],2)==2);
    // From here, even a link wrap regression cannot reach the host logger,
    // terminal, or actual connecting socket. If policy denies the guard, skip.
    if(!sandbox_transport()){puts("transport guard denied; not executed");return 77;}
    C(setlogmask(0)==255); C(setlogmask(LOG_MASK(LOG_INFO))==255);
    errno=72;syslog(LOG_DEBUG,"must not send");C(errno==72&&!sockets);
    syslog(INT_MIN,"invalid");syslog(0x400,"invalid");C(!sockets);
    C(setlogmask(255)==LOG_MASK(LOG_INFO));
    char id[40]="testing";
    openlog(id,LOG_PID|LOG_NDELAY|LOG_PERROR,LOG_LOCAL3);
    id[0]='x';C(sockets==1&&connects==1);
    errno=ENOENT;
    syslog(LOG_INFO,"n=%d %.1f %s: %m",42,1.5,"snow");
    read_exact(pair[0],"<158>Jan  1 00:00:00 testing[2468]: n=42 1.5 snow: No such file or directory\n");
    read_exact(errpipe[0],"testing[2468]: n=42 1.5 snow: No such file or directory\n");
    C(sends==1 && !opens);
    failure=ECONNREFUSED;
    vmsg(LOG_USER|LOG_NOTICE,"already\n");
    read_exact(pair[0],"<13>Jan  1 00:00:00 testing[2468]: already\n");
    read_exact(errpipe[0],"testing[2468]: already\n");
    C(sends==3&&connects==2&&!opens);
    openlog(NULL,LOG_CONS,LOG_USER);
    failure=EPERM;syslog(LOG_ERR,"private console fallback");
    read_exact(cons[0],": private console fallback\n");C(opens==1&&connects==2);
    openlog("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ",0,LOG_USER);
    char huge[1100];memset(huge,'A',sizeof(huge)-1);huge[sizeof(huge)-1]=0;
    syslog(LOG_INFO,"%s",huge);
    char expected[1025];const char head[]="<14>Jan  1 00:00:00 abcdefghijklmnopqrstuvwxyzABCDE: ";
    memcpy(expected,head,sizeof(head)-1);memset(expected+sizeof(head)-1,'A',1024-sizeof(head));
    expected[1023]='\n';expected[1024]=0;
    C(sent_size==1024);read_exact(pair[0],expected);
    closelog(); errno=0;closelog();C(errno==EBADF);
    openlog("child",0,LOG_USER);
    pid_t child=fork();C(child>=0);
    if(!child){syslog(LOG_NOTICE,"fork");_Exit(0);}
    int status;
    C(waitpid(child,&status,0)==child&&WIFEXITED(status)&&WEXITSTATUS(status)==0);
    read_exact(pair[0],"<13>Jan  1 00:00:00 child: fork\n");
    puts(fallback_pipe?"private syslog transport: owned pipe":"private syslog transport: anonymous unix socketpair");
    puts("mask priority facility varargs timestamp truncation reconnect stderr console fork");
    return 0;
}
