#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

struct cookie { unsigned calls, closes; char byte; };
static ssize_t rd(void *p, char *dst, size_t len)
{
    struct cookie *c=p;
    if(!len) return 0;
    dst[0]=c->byte;
    ++c->calls;
    return 1;
}
static ssize_t wr(void *p, const char *src, size_t len)
{
    struct cookie *c=p;
    if(len) { c->byte=src[0]; ++c->calls; }
    return (ssize_t)len;
}
static int close_cookie(void *p) { ++((struct cookie *)p)->closes; return 0; }
static void must(int ok) { if(!ok) abort(); }
static void check(const char *mode, int writing)
{
    struct cookie c={0,0,'q'};
    cookie_io_functions_t io={rd,wr,0,close_cookie};
    errno=EINTR;
    FILE *f=fopencookie(&c,mode,io);
    if(mode[0]!='r' && mode[0]!='w' && mode[0]!='a') {
        must(!f && errno==EINVAL && !c.calls && !c.closes);
        return;
    }
    must(f && errno==EINTR && !setvbuf(f,0,_IONBF,0));
    int update=strchr(mode,'+')!=0;
    int allowed=update || (writing ? mode[0]!='r' : mode[0]=='r');
    int r=writing ? fputc('X',f) : fgetc(f);
    must(allowed ? (r==(writing?'X':'q') && c.calls==1 && !ferror(f)) :
                   (r==EOF && !c.calls && ferror(f)));
    must(!fclose(f) && c.closes==1);
}
int main(void)
{
    long page=sysconf(_SC_PAGESIZE);
    must(page>=4096);
    char *mem=mmap(0,3*(size_t)page,PROT_NONE,MAP_ANONYMOUS|MAP_PRIVATE,-1,0);
    must(mem!=MAP_FAILED);
    char *p=mem+page;
    unsigned cases=0;
    static const char initial[]={'r','w','a','z',(char)0xff};
    static const char suffix[]={'b','e','x','?','+',(char)0xff};
    for(unsigned m=0;m<sizeof initial;m++)
        for(unsigned field=0;field<217;field++) {
            size_t n=field==216?0:3;
            char *s=p+page-n-2;
            must(!mprotect(p,page,PROT_READ|PROT_WRITE));
            s[0]=initial[m];
            for(unsigned j=0,k=field;j<n;j++,k/=6) s[j+1]=suffix[k%6];
            s[n+1]=0;
            must(!mprotect(p,page,PROT_READ));
            check(s,0); check(s,1); cases+=2;
        }
    for(unsigned m=0;m<3;m++) {
        must(!mprotect(p,page,PROT_READ|PROT_WRITE));
        memset(p,'?',page); p[0]=initial[m]; p[page-2]='+'; p[page-1]=0;
        must(!mprotect(p,page,PROT_READ));
        check(p,0); check(p,1); cases+=2;
    }
    must(!munmap(mem,3*(size_t)page));
    printf("PASS fopencookie guarded access grammar: %u cases\n",cases);
    return 0;
}
