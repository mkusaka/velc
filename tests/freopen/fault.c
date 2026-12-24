#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdio_ext.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>

static int fd=-1,hits;
ssize_t __real_write(int,const void *,size_t);
ssize_t __wrap_write(int f,const void *p,size_t n) {
    if(f==fd){hits++;errno=ENOSPC;return -1;}
    return __real_write(f,p,n);
}
int main(void) {
    FILE *f=tmpfile();
    if(!f || fputs("pending",f)<0||__fpending(f)!=7)return 1;
    fd=fileno(f);
    errno=0;
    if(freopen(NULL,"a+e",f)||errno!=ENOSPC||hits<1)return 2;
    errno=0;
    if(fcntl(fd,F_GETFD)!=-1||errno!=EBADF)return 3;
    return 0;
}
