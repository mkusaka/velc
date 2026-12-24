#define _GNU_SOURCE
#include <errno.h>
#include <grp.h>
#include <stdint.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>
#include <pthread.h>
#include <stdio.h>
static void *noop(void *p) { return p; }
int main(int argc,char **argv) {
    (void)argv;
    if(argc>1) {
        pthread_t t;
        if (pthread_create(&t,NULL,noop,NULL)||pthread_join(t,NULL)) return 6;
        /* The process wide change reports the kernel's own refusal. */
        errno=0; syscall(SYS_setuid,UINT32_MAX); int user=errno;
        errno=0; syscall(SYS_setgid,UINT32_MAX); int group=errno;
        errno=0; syscall(SYS_setgroups,SIZE_MAX,NULL); int list=errno;
        return user && group && list &&
               setuid(UINT32_MAX)==-1 && errno==user &&
               setgid(UINT32_MAX)==-1 && errno==group &&
               setgroups(SIZE_MAX,NULL)==-1 && errno==list ? 50 : 1;
    }
    errno=0; if(setuid(UINT32_MAX)!=-1 || errno==0)return 2;
    printf("setuid: %d\n",errno);
    errno=0; if(setgid(UINT32_MAX)!=-1 || errno==0)return 3;
    printf("setgid: %d\n",errno);
    errno=0; if(setgroups(SIZE_MAX,NULL)!=-1 || errno==0)return 4;
    printf("setgroups: %d\n",errno);
    errno=0; if(chroot("")!=-1 || errno==0)return 5;
    printf("empty chroot: %d\n",errno);
    return 50;
}
