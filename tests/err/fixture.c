#define _GNU_SOURCE 1
#include <err.h>
#include <errno.h>
#include <stdlib.h>
#include <stdio.h>
#include <stdarg.h>
#include <string.h>
#include <wchar.h>
#include <unistd.h>
#include <pthread.h>

extern char *__progname, *__progname_full;
static const char *ctor_initial;
__attribute__((constructor)) static void read_name(void){ctor_initial=program_invocation_short_name;}
static void done(void){
    fputs("exit-stdout\n",stdout);
    if(fwide(stderr,0)>0)fputws(L"exit-stderr\n",stderr);
    else fputs("exit-stderr\n",stderr);
}
static void around(int x, const char *fmt, ...) {
    va_list a;
    va_start(a,fmt);
    if(x==0) vwarn(fmt,a);
    else if(x==1) vwarnx(fmt,a);
    else if(x==2) verr(42,fmt,a);
    else verrx(43,fmt,a);
    va_end(a);
}
static void *worker(void *id) {
    const unsigned thread=*(unsigned *)id;
    for(unsigned i=0;i<64u;i++)warnx("thread %u/%u",thread,i);
    return NULL;
}
int main(int argc, char **argv) {
    if(argc<2)return 80;
    if(&__progname!=&program_invocation_short_name ||
       &__progname_full!=&program_invocation_name ||
       ctor_initial!=__progname || program_invocation_name!=argv[0])return 81;
    printf("[%s] [%s]\n",program_invocation_short_name,program_invocation_name);
    if(atexit(done))return 82;
    errno=ENOENT;
    if(!strcmp(argv[1],"warn")) {
        warn("GP:%d,%d,%d,%d,%d,%d FP:%.1f,%.1f,%.1f,%.1f,%.1f,%.1f,%.1f,%.1f,%.1f LD:%.1Lf",
              1,2,3,4,5,6, 0.0,1.0,2.0,3.0,4.0,5.0,6.0,7.0,8.0, (long double)96.5);
        warn(NULL);warnx(NULL);
        around(0,"direct %s %.1Lf","v", (long double)1.5);
        around(1,"direct %+d %.1f",-32,4.5);
        program_invocation_short_name="changed";
        warnx("mutation %s",__progname);
        errno=ENOTDIR;
        warnx("errno still %d",errno);
    } else if(!strcmp(argv[1],"err")) err(40,"fatal %s %.1f","e",5.5);
    else if(!strcmp(argv[1],"errx")) errx(41,NULL);
    else if(!strcmp(argv[1],"verr")) around(2,NULL);
    else if(!strcmp(argv[1],"verrx")) around(3,"fatal %.1Lf",(long double)3.5);
    else if(!strcmp(argv[1],"wide")) {
        if(fwide(stderr,1)<=0)return 84;
        warn("orient %.1Lf",(long double)2.5);
        printf("orientation:%d\n",fwide(stderr,0)>0);
    } else if(!strcmp(argv[1],"failformat")){
        warn("%lc",(wint_t)0x110000u);
    } else if(!strcmp(argv[1],"threads")){
        pthread_t threads[4];
        unsigned ids[4];
        for(unsigned i=0;i<4;i++) {
            ids[i]=i;
            if(pthread_create(threads+i,NULL,worker,ids+i))return 87;
        }
        for(unsigned i=0;i<4;i++)if(pthread_join(threads[i],NULL))return 88;
    } else if(!strcmp(argv[1],"closed")){
        if(close(2))return 85;
        warnx("cannot write");
        printf("post-errno:%d\n",errno);
    } else return 86;
    return 0;
}
