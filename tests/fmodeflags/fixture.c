#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

extern int __fmodeflags(const char *);
static int oracle(const char *s)
{
    return (strchr(s,'+') ? O_RDWR : *s=='r' ? O_RDONLY : O_WRONLY)
        | (strchr(s,'x') ? O_EXCL : 0)
        | (strchr(s,'e') ? O_CLOEXEC : 0)
        | (*s!='r' ? O_CREAT : 0)
        | (*s=='w' ? O_TRUNC : 0)
        | (*s=='a' ? O_APPEND : 0);
}
int main(void)
{
    long page = sysconf(_SC_PAGESIZE);
    if (page < 4096) return 1;
    char *block = mmap(0, 3*(size_t)page, PROT_NONE, MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if (block==MAP_FAILED) return 2;
    char *p=block+page;
    if(mprotect(p,page,PROT_READ|PROT_WRITE)) return 3;
    unsigned count=0;
    for (unsigned len=0;len<=4;len++) {
        for(unsigned first=1;first<=255;first++)
            for(unsigned mask=0;mask<8;mask++) {
                char *s=p+page-len-1;
                memset(s,0,len+1);
                if(len) s[0]=(char)first;
                for (unsigned j=1;j<len;j++)
                    s[j]=(mask&(1u<<(j-1))) ? "+xe"[j-1] : (char)0xff;
                int want=oracle(s);
                if(mprotect(p,page,PROT_READ)) return 4;
                errno=EINTR;
                int got=__fmodeflags(s);
                if(errno!=EINTR || got!=want) return 5;
                if(mprotect(p,page,PROT_READ|PROT_WRITE)) return 6;
                count++;
            }
    }
    memset(p,'?',page);
    p[page-4]='+';
    p[page-3]='e';
    p[page-2]='x';
    p[page-1]=0;
    int want=oracle(p);
    if(mprotect(p,page,PROT_READ)) return 7;
    errno=EBUSY;
    if(__fmodeflags(p)!=want || errno!=EBUSY) return 8;
    printf("PASS __fmodeflags %u guarded cases\n",count+1);
    return munmap(block,3*(size_t)page)!=0;
}
