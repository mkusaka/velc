#define _GNU_SOURCE
#include <sys/stat.h>
#include <fcntl.h>
#include <unistd.h>
#include <errno.h>
#include <string.h>
#include <stdlib.h>
extern int __xstat(int,const char*,struct stat*);
extern int __lxstat(int,const char*,struct stat*);
extern int __fxstat(int,int,struct stat*);
extern int __fxstatat(int,int,const char*,struct stat*,int);
extern int __xmknod(int,const char*,mode_t,dev_t*);
extern int __xmknodat(int,int,const char*,mode_t,dev_t*);
static void ck(int ok){if(!ok)abort();}
static void eq(struct stat*a,struct stat*b){
 ck(!memcmp(a,b,sizeof *a));
}
int main(void){
 int fd=open("regular",O_CREAT|O_RDWR|O_EXCL,0600);
 ck(fd>=0&&write(fd,"x",1)==1&&symlink("regular","link")==0);
 struct stat a,b,keep;
 for(int v=-1;v<4;v++){
  memset(&a,0xcc,sizeof a);memset(&b,0xcc,sizeof b);
  ck(stat("regular",&a)==0&&__xstat(v,"regular",&b)==0);eq(&a,&b);
  for(int i=36;i<40;i++)ck(((unsigned char*)&b)[i]==0);
  for(int i=120;i<144;i++)ck(((unsigned char*)&b)[i]==0);
  ck(lstat("link",&a)==0&&__lxstat(v,"link",&b)==0&&S_ISLNK(b.st_mode));eq(&a,&b);
  ck(fstat(fd,&a)==0&&__fxstat(v,fd,&b)==0);eq(&a,&b);
  ck(fstatat(AT_FDCWD,"link",&a,AT_SYMLINK_NOFOLLOW)==0&&__fxstatat(v,AT_FDCWD,"link",&b,AT_SYMLINK_NOFOLLOW)==0);eq(&a,&b);
  memset(&b,0xa5,sizeof b);memcpy(&keep,&b,sizeof b);
  ck(__xstat(v,"missing",&b)==-1&&errno==ENOENT);eq(&keep,&b);
 }
 dev_t dev=0;
 ck(__xmknod(9,"pipe",S_IFIFO|0600,&dev)==0&&lstat("pipe",&b)==0&&S_ISFIFO(b.st_mode));
 ck(__xmknodat(-3,AT_FDCWD,"pipe2",S_IFIFO|0600,&dev)==0&&lstat("pipe2",&b)==0&&S_ISFIFO(b.st_mode));
 ck(lchmod("regular",0640)==0&&fstat(fd,&b)==0&&(b.st_mode&0777)==0640);
 ck(lchmod("link",0777)==-1&&errno==EOPNOTSUPP&&fstat(fd,&b)==0&&(b.st_mode&0777)==0640);
 return close(fd)!=0;
}
