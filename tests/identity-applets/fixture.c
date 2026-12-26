#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
static int db[3];
static int ro(const char *name) {
 int fd=open(name,O_RDONLY|O_CLOEXEC|O_NOFOLLOW);
 struct stat s;
 if(fd<0||fstat(fd,&s)||!S_ISREG(s.st_mode)||s.st_size>4096)_exit(110);
 return fd;
}
#define DENY(n) BPF_JUMP(BPF_JMP|BPF_JEQ|BPF_K,n,0,1),BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_KILL_PROCESS)
__attribute__((constructor)) static void confine(void){
 db[0]=ro("passwd.fixture");db[1]=ro("group.fixture");db[2]=ro("empty.fixture");
 struct sock_filter code[]={BPF_STMT(BPF_LD|BPF_W|BPF_ABS,0),DENY(SYS_getuid),DENY(SYS_geteuid),DENY(SYS_getgid),DENY(SYS_getegid),DENY(SYS_getgroups),DENY(SYS_getresuid),DENY(SYS_getresgid),DENY(SYS_open),DENY(SYS_openat),DENY(437),DENY(SYS_socket),DENY(SYS_connect),DENY(SYS_socketpair),DENY(SYS_setuid),DENY(SYS_setgid),DENY(SYS_setgroups),DENY(SYS_setresuid),DENY(SYS_setresgid),DENY(SYS_setreuid),DENY(SYS_setregid),DENY(SYS_execve),DENY(SYS_execveat),BPF_STMT(BPF_RET|BPF_K,SECCOMP_RET_ALLOW)};
 struct sock_fprog p={sizeof code/sizeof *code,code};
 if(syscall(SYS_prctl,38,1,0,0,0)||syscall(SYS_seccomp,1,0,&p))_exit(111);
}
uid_t __wrap_getuid(void){return 12001;}
uid_t __wrap_geteuid(void){return 12002;}
gid_t __wrap_getgid(void){return 13001;}
gid_t __wrap_getegid(void){return 13002;}
int __wrap_getgroups(int n,gid_t *p){if(!n)return 2;if(n<2){errno=EINVAL;return -1;}p[0]=13001;p[1]=13003;return 2;}
static FILE *stream(int i){int fd=dup(db[i]);if(fd<0||lseek(fd,0,SEEK_SET)<0)_exit(112);FILE *f=fdopen(fd,"r");if(!f)_exit(113);return f;}
FILE *__wrap_fopen(const char *p,const char *mode){
 if(mode[0]!='r'||strchr(mode,'+'))_exit(114);
 if(!strcmp(p,"/etc/passwd"))return stream(0);
 if(!strcmp(p,"/etc/group"))return stream(1);
 if(!strcmp(p,"/dev/null"))return stream(2);
 _exit(115);
}
/* velc has no function of its own for the query. Without local sockets it
   reads an empty answer, as musl does. */
int __wrap_socket(int domain,int type,int protocol){(void)domain;(void)type;(void)protocol;errno=EAFNOSUPPORT;return -1;}
FILE *__wrap___nscd_query(int32_t req,const char *key,int32_t *out,size_t size,int *swap){
 (void)req;(void)key;memset(out,0,size);*swap=0;return stream(2);
}
