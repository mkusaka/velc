#include <errno.h>
#include <fcntl.h>
#include <fmtmsg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#ifdef TRACK_NATIVE_MODE
extern int __velc_cancel_mode_metadata(int,int *);
#endif

#ifdef WRAP_CONSOLE
int __wrap_open(const char *path, int flags, ...)
{
    if(strcmp(path,"/dev/console") || flags!=O_WRONLY)_exit(91);
    const char *s=getenv("OWN_CONSOLE");
    if(!s){errno=ENOENT;return -1;}
    int fd=atoi(s);
    if(fd<3)_exit(92);
    return dup(fd);
}
#endif

int main(int argc,char **argv)
{
    if(argc!=5)return 2;
    int bits=atoi(argv[1]), sev=atoi(argv[2]), f=atoi(argv[3]), close_stderr=atoi(argv[4]);
#ifndef WRAP_CONSOLE
    if(bits&MM_CONSOLE)return 3; /* Owned PIE never requests /dev/console. */
#endif
    if(close_stderr&&close(2))return 4;
    const char *const texts[4]={"SVC:JOB","cafe\303\251\347\225\214","fix item","TAG-7"};
    const char *p[4];
    for(int i=0;i<4;i++){
        const int selection=(f>>(i*2))&3;
        p[i]=selection==0?NULL:selection==1?"":texts[i];
    }
#ifdef TRACK_NATIVE_MODE
    if(__velc_cancel_mode_metadata(2,NULL)!=0)return 5;
#endif
    errno=73;
    int ret=fmtmsg(bits,p[0],sev,p[1],p[2],p[3]);
    int e=errno;
#ifdef TRACK_NATIVE_MODE
    int old=-1;
    if(__velc_cancel_mode_metadata(0,&old)!=0||old!=2)return 6;
#endif
    return printf("%d %d\n",ret,e)<0?7:0;
}
