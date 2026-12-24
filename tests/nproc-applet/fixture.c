#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <string.h>
#include <unistd.h>
#include <sys/syscall.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
static int cpus;
#define DENY(n) BPF_JUMP(BPF_JMP|BPF_JEQ|BPF_K,n,0,1),BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_KILL_PROCESS)
__attribute__((constructor)) static void confine(void){
 cpus=open("cpu.fixture",O_RDONLY|O_DIRECTORY|O_CLOEXEC|O_NOFOLLOW);
 if(cpus<0)_exit(110);
 struct sock_filter code[]={BPF_STMT(BPF_LD|BPF_W|BPF_ABS,0),DENY(SYS_sched_getaffinity),DENY(SYS_sched_setaffinity),DENY(SYS_sysinfo),DENY(SYS_open),DENY(SYS_openat),DENY(437),DENY(SYS_socket),DENY(SYS_connect),DENY(SYS_socketpair),DENY(SYS_execve),DENY(SYS_execveat),BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_ALLOW)};
 struct sock_fprog p={sizeof code/sizeof *code,code};
 if(syscall(SYS_prctl,38,1,0,0,0)||syscall(SYS_seccomp,1,0,&p))_exit(111);
}
int __wrap_sched_getaffinity(pid_t pid,size_t n,cpu_set_t *set) {
 const unsigned ids[]={0,3,8,63,64,512,1023,4094,30000};
 if(pid || (n!=2048&&n!=4096))_exit(112);
 if(n==2048){errno=EINVAL;return -1;}
 unsigned char *p=(unsigned char *)set;
 memset(p,0,n);
 for(unsigned i=0;i<sizeof ids/sizeof *ids;i++)p[ids[i]/8]|=1u<<(ids[i]%8);
 return 0;
}
DIR *__wrap_opendir(const char *name) {
 if(strcmp(name,"/sys/devices/system/cpu"))_exit(113);
 DIR *out=fdopendir(cpus);
 if(!out)_exit(114);
 return out;
}
