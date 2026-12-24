#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/random.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
static char name[120];
static int owned;
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);if(owned)shm_unlink(name);return 1;}}while(0)
int main(void){
 uint64_t key=0;
 K(getrandom(&key,sizeof key,0)==sizeof key);
 K(snprintf(name,sizeof name,"///velc-owned-shm-%d-%016lx",(int)getpid(),(unsigned long)key)>0);
 mode_t old=umask(0027);
 int fd=shm_open(name,O_RDWR|O_CREAT|O_EXCL,0766);
 umask(old);
 K(fd>=0);owned=1;
 K((fcntl(fd,F_GETFD)&FD_CLOEXEC) && (fcntl(fd,F_GETFL)&O_NONBLOCK));
 struct stat st;K(fstat(fd,&st)==0 && (st.st_mode&0777)==0740 && st.st_size==0);
 errno=0;K(shm_open(name+3,O_RDWR|O_CREAT|O_EXCL,0600)==-1 && errno==EEXIST);
 K(ftruncate(fd,4096)==0);
 int ro=shm_open(name+3,O_RDONLY,0);
 K(ro>=0 && (fcntl(ro,F_GETFL)&O_ACCMODE)==O_RDONLY && (fcntl(ro,F_GETFD)&FD_CLOEXEC));
 char *a=mmap(0,4096,PROT_READ|PROT_WRITE,MAP_SHARED,fd,0);
 const char *b=mmap(0,4096,PROT_READ,MAP_SHARED,ro,0);
 K(a!=MAP_FAILED && b!=MAP_FAILED && munmap((void*)b,4096)==0 && close(ro)==0);
 memcpy(a,"owned",6);
 pid_t p=fork();K(p>=0);
 if(p==0){if(memcmp(a,"owned",6))_exit(23);memcpy(a+16,"child",6);_exit(0);}
 int stc;K(waitpid(p,&stc,0)==p && stc==0 && !memcmp(a+16,"child",6));
 K(shm_unlink(name+1)==0);owned=0;
 errno=0;K(shm_open(name,O_RDONLY,0)==-1 && errno==ENOENT);
 int fresh=shm_open(name,O_RDWR|O_CREAT|O_EXCL,0600);
 K(fresh>=0);owned=1;
 K(fstat(fresh,&st)==0 && st.st_size==0 && !memcmp(a,"owned",6) && !memcmp(a+16,"child",6));
 K(close(fresh)==0 && shm_unlink(name)==0);owned=0;
 K(munmap(a,4096)==0 && close(fd)==0);
 const char *bad[]={"","/","/..",".","a/b","///a/b"};
 for(size_t j=0;j<sizeof bad/sizeof *bad;j++){
  errno=0;K(shm_open(bad[j],O_RDONLY,0)==-1 && errno==EINVAL);
  errno=0;K(shm_unlink(bad[j])==-1 && errno==EINVAL);
 }
 char big[260];memset(big,'x',sizeof big);big[259]=0;
 K(shm_open(big,O_RDONLY,0)==-1 && errno==ENAMETOOLONG);
 K(shm_unlink(big)==-1 && errno==ENAMETOOLONG);
 puts("POSIX shm owned exclusive inode, flags and mode, shared fork, unlink/recreate lifetimes");
 return 87;
}
