#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <semaphore.h>
#include <stdio.h>
#include <string.h>
#include <sys/random.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
#include <stdint.h>
static char name[96], race[96];
static int own, own_race;
static void cleanup(void) {
 if(own) sem_unlink(name);
 if(own_race) sem_unlink(race);
}
#define K(x) do { if(!(x)){fprintf(stderr,"%d errno %d\n",__LINE__,errno);cleanup();return 1;} } while(0)
int main(void) {
 _Static_assert(sizeof(sem_t)==32 && _Alignof(sem_t)==4,"musl sem_t");
 uint64_t key;
 K(getrandom(&key,sizeof key,0)==sizeof key);
 K(snprintf(name,sizeof name,"/velc-owned-namedsem-%d-%016lx",(int)getpid(),(unsigned long)key)>0);
 K(snprintf(race,sizeof race,"%s-r",name)>0);
 mode_t m=umask(0027);
 sem_t *p=sem_open(name,O_CREAT|O_EXCL,0777,1);
 umask(m);
 K(p!=SEM_FAILED);own=1;
 char path[128];struct stat st;
 K(snprintf(path,sizeof path,"/dev/shm%s",name)>0 && stat(path,&st)==0);
 K((st.st_mode&0777)==0640 && st.st_size==sizeof(sem_t));
 errno=0;K(sem_open(name,O_CREAT|O_EXCL,0777,UINT_MAX)==SEM_FAILED && errno==EEXIST);
 sem_t *q=sem_open(name,O_CREAT,0777,UINT_MAX);K(q==p);
 K(sem_open(name+1,0)==p && sem_close(p)==0);
 int n;
 K(sem_getvalue(p,&n)==0 && n==1 && sem_wait(p)==0);
 errno=0;K(sem_trywait(q)==-1 && errno==EAGAIN);
 pid_t child=fork();K(child>=0);
 if(child==0){int ok=sem_post(q)==0 && sem_close(q)==0;_exit(ok?0:2);}
 int status;
 K(waitpid(child,&status,0)==child && status==0);
 K(sem_getvalue(q,&n)==0 && n==1);
 K(sem_unlink(name)==0);own=0;
 errno=0;K(sem_open(name,0)==SEM_FAILED && errno==ENOENT);
 sem_t *z=sem_open(name,O_CREAT|O_EXCL,0600,3);
 K(z!=SEM_FAILED);own=1;K(z!=q && sem_getvalue(z,&n)==0 && n==3);
 K(sem_close(q)==0 && sem_getvalue(p,&n)==0 && n==1 && sem_close(p)==0);
 K(sem_close(z)==0 && sem_unlink(name)==0);own=0;
 K(sem_open("",0)==SEM_FAILED && errno==EINVAL);
 K(sem_open("///",0)==SEM_FAILED && errno==EINVAL);
 K(sem_open("/.",0)==SEM_FAILED && errno==EINVAL);
 K(sem_open("/..",0)==SEM_FAILED && errno==EINVAL);
 K(sem_open("//invalid/component",0)==SEM_FAILED && errno==EINVAL);
 char big[260];memset(big,'x',sizeof big);big[259]=0;
 K(sem_open(big,0)==SEM_FAILED && errno==ENAMETOOLONG);
 big[258]='/';K(sem_open(big,0)==SEM_FAILED && errno==EINVAL);
 K(sem_open(race,O_CREAT|O_EXCL,0600,UINT_MAX)==SEM_FAILED && errno==EINVAL);
 int start[2];K(pipe(start)==0);
 child=fork();K(child>=0);
 if(child==0){ char ch;
  if(read(start[0],&ch,1)!=1)_exit(7);
  sem_t *r=sem_open(race,O_CREAT|O_EXCL,0600,7);
  if(r==SEM_FAILED)_exit(errno==EEXIST?3:8);
  _exit(sem_close(r)==0?4:9);
 }
 K(write(start[1],"s",1)==1);close(start[0]);close(start[1]);
 sem_t *r=sem_open(race,O_CREAT|O_EXCL,0600,9);
 int observed=errno;
 if(r!=SEM_FAILED)own_race=1;
 K(waitpid(child,&status,0)==child && WIFEXITED(status));
 if(WEXITSTATUS(status)==4)own_race=1;
 K(own_race && ((r==SEM_FAILED && observed==EEXIST && WEXITSTATUS(status)==4) ||
               (r!=SEM_FAILED && WEXITSTATUS(status)==3)));
 if(r!=SEM_FAILED)K(sem_close(r)==0);
 r=sem_open(race,0);K(r!=SEM_FAILED && sem_getvalue(r,&n)==0 && n==(WEXITSTATUS(status)==4?7:9));
 K(sem_close(r)==0 && sem_unlink(race)==0);own_race=0;
 puts("named semaphore permissions, references, inheritance, recycling, exclusive race");return 64;
}
