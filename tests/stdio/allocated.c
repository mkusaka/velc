#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define CHECK(c,id) do { if (!(c)) return id; } while (0)
static int repeat(char **p,char *dst,int fd,const char *fmt,...) {
    va_list a,b,c;
    va_start(a,fmt); va_copy(b,a); va_copy(c,a);
    int x=vasprintf(p,fmt,a);
    int y=vsprintf(dst,fmt,b);
    int z=vdprintf(fd,fmt,c);
    va_end(c); va_end(b); va_end(a);
    return x<0||x!=y||y!=z?-1:x;
}
int main(void) {
    int ends[2]; CHECK(pipe(ends)==0,1);
    char buf[704],printed[704],*p=NULL;
    for(int k=0;k<=512;k++) {
        int n=repeat(&p,buf,ends[1],"%%:%0*lld/%08X/%s/%d/%c/%ld/%zu/%.*s",k,
               LLONG_MIN,(unsigned)k,"test",-1,'a',LONG_MIN,SIZE_MAX,k%6,"scale");
        CHECK(n>0 && (size_t)n<sizeof(buf) && p && p[n]==0,2);
        CHECK(read(ends[0],printed,n)==n,3);
        CHECK(!memcmp(printed,buf,n)&&!memcmp(p,buf,n+1),4);
        CHECK(write(1,p,n)==n,5);
        free(p);
    }
    /* Stream groups end at limb boundaries, not at the scientific radix point. */
    for(int k=0;k<=19;k++) {
        int n=repeat(&p,buf,ends[1],"%.*e/%.*Le/%.*f/%.*g",k,1.23456789123e-14,
                     k,1234567890123456.25L,k,1234567890.125,k,9.99999999999e-10);
        CHECK(n>0 && (size_t)n<sizeof(buf) && p,12);
        CHECK(read(ends[0],printed,n)==n,13);
        CHECK(!memcmp(printed,buf,n)&&!memcmp(p,buf,n+1),14);
        free(p);
    }
    CHECK(asprintf(&p,"%s","")==0&&p&&p[0]==0,6); free(p);
    int n=sprintf(buf,"%09d %s %c %zu",18,"hello",0,(size_t)123);
    CHECK(asprintf(&p,"%09d %s %c %zu",18,"hello",0,(size_t)123)==n,7);
    CHECK(dprintf(ends[1],"%09d %s %c %zu",18,"hello",0,(size_t)123)==n,8);
    CHECK(read(ends[0],printed,n)==n&&!memcmp(printed,buf,n)&&!memcmp(buf,p,n+1),9);
    free(p);
    errno=0; CHECK(dprintf(-1,"%s","x")==-1&&errno==EBADF,10);
    CHECK(!close(ends[0])&&!close(ends[1]),11);
    return 0;
}
