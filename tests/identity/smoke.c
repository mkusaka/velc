#define _GNU_SOURCE
#include <errno.h>
#include <grp.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>
#include <pthread.h>
#include <stdio.h>
static void *noop(void *p) { return p; }
int main(int argc,char **argv) {
    (void)argv;
    if(argc>1) {
        pthread_t t;
        if (pthread_create(&t,NULL,noop,NULL)||pthread_join(t,NULL)) return 6;
        return setuid(UINT32_MAX)==-1 && errno==ENOTSUP &&
               setgid(UINT32_MAX)==-1 && errno==ENOTSUP &&
               setgroups(SIZE_MAX,NULL)==-1 && errno==ENOTSUP ? 50 : 1;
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
