#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

struct memory { int reads; char mode; };
static ssize_t pull(void *p,char *dst,size_t n)
{
    struct memory *c=p;
    if(c->reads++ || !n) return 0;
    memset(dst,'r',n);
    return (ssize_t)n;
}
static int seek(void *p,off_t *off,int whence)
{
    struct memory *c=p;
    char code=whence==SEEK_CUR && *off<0 ? 'R' : '?';
    if ((c->mode=='f' && errno!=EDOM) || (c->mode=='z' && errno!=ERANGE)) code='?';
    if(write(1,&code,1)!=1) _Exit(70);
    return 0;
}
static ssize_t push(void *p,const char *src,size_t n)
{
    struct memory *c=p;
    char code=n==2 && src && src[0]=='X' && src[1]=='Y' ? 'W' : !n && !src ? 'Z' : '?';
    if(write(1,&code,1)!=1) _Exit(71);
    if(n && c->mode=='f') { errno=EDOM; return -1; }
    if(n && c->mode=='p') return 1;
    if(!n && c->mode=='z') { errno=ERANGE; return -1; }
    return (ssize_t)n;
}
static int on_close(void *p) { (void)p; return 73; }
static void tail(void) { if(write(1,"A",1)!=1) _Exit(72); }
static void require(int valid) { if(!valid) _Exit(90); }
int main(int argc,char **argv)
{
    require(argc==2);
    int fd=memfd_create("owned-exit-audit",0);
    require(fd>=0 && write(fd,"012345",6)==6 && lseek(fd,0,SEEK_SET)==0);
    pid_t child=fork();
    require(child>=0);
    if (!child) {
        static struct memory c;
        c.mode=argv[1][0];
        FILE *infd=fdopen(fd,"r");
        require(infd && fgetc(infd)=='0');
        FILE *in=fopencookie(&c,"r",(cookie_io_functions_t){pull,0,seek,on_close});
        require(in && fgetc(in)=='r');
        FILE *out=fopencookie(&c,"w",(cookie_io_functions_t){0,push,0,on_close});
        require(out && !atexit(tail));
        if(c.mode!='e') require(fwrite("XY",1,2,out)==2);
        if(c.mode=='o') require(!fflush(out));
        if(c.mode=='c') require(fclose(out)==73);
        exit(0);
    }
    int status;
    require(waitpid(child,&status,0)==child && WIFEXITED(status) && WEXITSTATUS(status)==0);
    off_t off=lseek(fd,0,SEEK_CUR);
    require(off==1 && !close(fd));
    require(write(1," 1\n",3)==3);
    _Exit(0);
}
