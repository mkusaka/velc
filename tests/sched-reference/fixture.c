#define _GNU_SOURCE
#include <sched.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <sys/syscall.h>
struct insn { unsigned short code; unsigned char jt,jf; unsigned k; };
struct prog { unsigned short len; struct insn *filter; };
static int nosched(void){
    /* x86_64 142..145: sched_{set,get}param, sched_{set,get}scheduler.
       Refuse every such syscall in *this fixture process*. */
    struct insn ins[]={ {0x20,0,0,0},{0x35,0,1,142},{0x25,0,1,145},{0x06,0,0,0x7fff0000},{0x06,0,0,0x80000000} };
    struct prog p={(unsigned short)(sizeof ins/sizeof ins[0]),ins};
    return syscall(157,38,1,0,0,0)||syscall(317,1,0,&p);
}
int main(void){
    if(nosched())return 2;
    struct sched_param p;unsigned checks=0;
    const int policies[]={SCHED_OTHER,SCHED_FIFO,SCHED_RR,SCHED_BATCH,SCHED_IDLE,SCHED_DEADLINE};
    const int pri[]={0,1,10,99};
    for(unsigned j=0;j<sizeof pri/sizeof *pri;j++)for(unsigned i=0;i<sizeof policies/sizeof *policies;i++){
        memset(&p,0x53,sizeof p);p.sched_priority=pri[j];unsigned char old[sizeof p];memcpy(old,&p,sizeof p);
        errno=37;if(sched_getparam(0,&p)!=-1||errno!=ENOSYS||memcmp(old,&p,sizeof p)) return 3;
        errno=79;if(sched_getscheduler(0)!=-1||errno!=ENOSYS)return 4;
        errno=37;if(sched_setparam(0,&p)!=-1||errno!=ENOSYS||memcmp(old,&p,sizeof p))return 5;
        errno=79;if(sched_setscheduler(0,policies[i],&p)!=-1||errno!=ENOSYS||memcmp(old,&p,sizeof p))return 6;
        checks+=4;
    }
    printf("%u pinned ENOSYS dispositions; native scheduler syscalls prohibited\n",checks);return 0;
}
