#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#ifndef PUBLIC_ONLY
extern void __procfdname(char *,unsigned);
static int one(unsigned fd){
    char expected[40],got[40];memset(got,0x5a,sizeof got);
    int n=snprintf(expected,sizeof expected,"/proc/self/fd/%u",fd);
    errno=EDOM;__procfdname(got+3,fd);
    if(errno!=EDOM||n<15||n>24||memcmp(expected,got+3,(size_t)n+1))return 1;
    for(int i=0;i<3;i++)if(got[i]!=0x5a)return 2;
    for(int i=n+4;i<(int)sizeof(got);i++)if(got[i]!=0x5a)return 3;
    return 0;
}
#endif
static int same(const struct stat *a,const struct stat *b){return a->st_dev==b->st_dev&&a->st_ino==b->st_ino;}
int main(void){
#ifndef PUBLIC_ONLY
    unsigned pow=1;
    for(int i=0;i<10;i++,pow*=10){
        if(one(pow-1)||one(pow)||one(pow+1))return 1;
    }
    if(one(UINT_MAX)||one(0))return 2;
    unsigned x=0xc058f1c1;
    for(int i=0;i<8192;i++){x^=x<<13;x^=x>>17;x^=x<<5;if(one(x))return 3;}
#endif
    int fd=memfd_create("procfd-owned",MFD_CLOEXEC);
    if(fd<0)return 4;
    char path[32];struct stat a,b;
#ifdef PUBLIC_ONLY
    if(snprintf(path,sizeof path,"/proc/self/fd/%u",(unsigned)fd)<0)return 5;
#else
    __procfdname(path,(unsigned)fd);
#endif
    int op=open(path,O_PATH|O_CLOEXEC);
    if(op<0||fstat(fd,&a)||fstat(op,&b)||!same(&a,&b))return 6;
    if(fchmod(op,0600)||fstat(fd,&a)||(a.st_mode&0777)!=0600)return 7;
    if(close(op)||close(fd))return 8;
    int master=posix_openpt(O_RDWR|O_NOCTTY|O_CLOEXEC);
    if(master<0||grantpt(master)||unlockpt(master))return 9;
    char expected[128],actual[128];
    if(ptsname_r(master,expected,sizeof expected))return 10;
    int slave=open(expected,O_RDWR|O_NOCTTY|O_CLOEXEC);
    if(slave<0||ttyname_r(slave,actual,sizeof actual)||strcmp(actual,expected))return 11;
    if(fstat(slave,&a)||stat(actual,&b)||!same(&a,&b)||close(slave)||close(master))return 12;
    puts("owned memfd inode + O_PATH fchmod; own newly allocated PTY path/inode");
    return 0;
}
