#define _GNU_SOURCE 1
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <locale.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define C(p) do { if (!(p)) { dprintf(2,"fixture line %d errno %d\n",__LINE__,errno); _Exit(94); } } while(0)
static int usev(char *out,size_t n,const char *f,...)
{
    va_list ap; va_start(ap,f); int r=vsnprintf(out,n,f,ap); va_end(ap); return r;
}
int main(void)
{
    const int err[]={0,ENOENT,EBADF,EACCES,EINVAL,-17,INT_MAX,INT_MIN};
    const char *locales[]={"C","C.UTF-8"};
    for(size_t l=0;l<2;++l){
        C(setlocale(LC_ALL,locales[l]));
        for(size_t k=0;k<sizeof(err)/sizeof(*err);++k){
            char buf[128], tight[9];
            const char *fmt="%d|%%m|%-*.*m|%s|%m|%d";
            errno=err[k];
            int rc=usev(buf,sizeof(buf),fmt,15,12,8,"fin",37);
            int after=errno;
            C(rc>0 && (size_t)rc<sizeof(buf) && after==err[k]);
            errno=err[k];
            int r=snprintf(tight,sizeof(tight),fmt,15,12,8,"fin",37);
            C(r==rc && errno==err[k] && tight[sizeof(tight)-1]==0 && !memcmp(tight,buf,sizeof(tight)-1));
            errno=err[k];
            C(snprintf(NULL,0,fmt,15,12,8,"fin",37)==rc && errno==err[k]);
            int pp[2]; C(pipe(pp)==0);
            FILE *s=fdopen(pp[1],"w");C(s);
            errno=err[k];
            C(fprintf(s,fmt,15,12,8,"fin",37)==rc && errno==err[k]);
            C(fclose(s)==0);
            char stream[128];
            C(read(pp[0],stream,sizeof(stream))==rc && !memcmp(stream,buf,(size_t)rc));
            C(close(pp[0])==0);
            printf("%s:%d:%d:%d:%s\n",locales[l],err[k],after,rc,buf);
        }
    }
    int pipefd[2]; C(pipe2(pipefd,O_NONBLOCK|O_CLOEXEC)==0);
    char fill[4096]={0}; unsigned total=0;
    for (;;) {
        ssize_t n=write(pipefd[1],fill,sizeof(fill));
        if(n<0){ C(errno==EAGAIN); break; }
        C(n>0 && (total+=(unsigned)n)<1048576);
    }
    const char *plain="%m";
    errno=ENOENT; C(dprintf(pipefd[1],plain)<0 && errno==EAGAIN);
    C(close(pipefd[0])==0 && close(pipefd[1])==0);
    char buf[12];
    char invalid[]={'%','l','m',0};
    errno=ENOENT; C(usev(buf,sizeof(buf),invalid)<0 && errno==EINVAL);
    /* A precision does not make %m consume an argument or stop preflight. */
    buf[0]='x'; errno=ENOENT;
    C(usev(buf,sizeof(buf),"prefix %.1m %lm")==-1 && errno==EINVAL && !buf[0]);
    puts("actual output EAGAIN and invalid length modifier");
    return 0;
}
