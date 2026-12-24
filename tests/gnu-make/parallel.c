/* The only recipe endpoint in this synthetic build. No shell or PATH search.
   Subgoals run the same pinned application; all file names are local literals. */
#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
static void fail(const char *s) { (void)write(2,s,strlen(s));_Exit(98); }
static void append(const char *name,const char *s) {
    int fd=open(name,O_CREAT|O_WRONLY|O_APPEND,0600);
    if (fd<0||write(fd,s,strlen(s))!=(ssize_t)strlen(s)||close(fd)) fail("fixture output failed\n");
}
static int exists(const char *name) { struct stat st;return stat(name,&st)==0 && S_ISREG(st.st_mode); }
static void join_tokens(void) {
    const char *s=getenv("MAKEFLAGS"),*p=s?strstr(s,"--jobserver-auth="):0;char *end;long r,w;
    if (!p) fail("no inherited jobserver authorization\n");
    p+=strlen("--jobserver-auth=");errno=0;r=strtol(p,&end,10);
    if (end==p||*end!=','||errno||r<0||r>65535) fail("invalid read descriptor\n");
    p=end+1;w=strtol(p,&end,10);
    if (end==p||(*end && *end!=' ')||errno||w<0||w>65535||r==w) fail("invalid write descriptor\n");
    struct stat a,b;
    if (fstat((int)r,&a)||fstat((int)w,&b)||!S_ISFIFO(a.st_mode)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)
        fail("jobserver pipe not inherited\n");
}
int main(int argc,char **argv,char **envp) {
    if(argc!=3||strcmp(argv[1],"-c"))return 97;
    const char *cmd=argv[2];
    if(!strcmp(cmd,"nested")) {
        join_tokens();char *const a[]={"./make","-s","-rR","-f","child.mk","left.out",0};
        execve("./make",a,envp);return 96;
    }
    if(!strcmp(cmd,"left")||!strcmp(cmd,"right")) {
        int l=!strcmp(cmd,"left");join_tokens();
        append(l?"started.left":"started.right","ready\n");
        const struct timespec wait={0,5000000};
        unsigned limit=400;
        while(!exists(l?"started.right":"started.left")) { if(!limit--)return 54; nanosleep(&wait,0); }
        append(l?"left.out":"right.out",l?"left result\n":"right result\n");return 0;
    }
    if(!strcmp(cmd,"combine")) {
        if(!exists("left.out")||!exists("right.out"))return 93;
        append("combined","result from two prerequisites\n");return 0;
    }
    if(!strcmp(cmd,"controlled-failure")) {append("partial.out","uncommitted\n");return 17;}
    return 95;
}
