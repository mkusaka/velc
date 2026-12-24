#define _GNU_SOURCE
#include <sys/xattr.h>
#include <fcntl.h>
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#define K(x) do {if(!(x)){fprintf(stderr,"%d errno=%d\n",__LINE__,errno);return 1;}}while(0)
int main(void) {
 const char *p="fixture",*s="alias",*a="user.velc_binary",*b="user.velc_empty";
 static const char in[]={0,'A',(char)255,'Z'};
 char out[128];
 int fd=open(p,O_CREAT|O_EXCL|O_RDWR,0600);
 K(fd>=0 && symlink(p,s)==0);
 errno=0; K(setxattr(p,a,in,sizeof in,XATTR_REPLACE)==-1 && errno==ENODATA);
 K(setxattr(p,a,in,sizeof in,XATTR_CREATE)==0);
 errno=0; K(lsetxattr(p,a,in,sizeof in,XATTR_CREATE)==-1 && errno==EEXIST);
 K(fsetxattr(fd,b,0,0,XATTR_CREATE)==0);
 K(getxattr(s,a,0,0)==sizeof in);
 K(lgetxattr(p,a,out,sizeof out)==sizeof in && !memcmp(in,out,sizeof in));
 K(fgetxattr(fd,b,0,0)==0);
 memset(out,'x',sizeof out);
 errno=0; K(fgetxattr(fd,a,out,2)==-1 && errno==ERANGE && out[0]=='x' && out[2]=='x');
 K(fgetxattr(fd,a,out,sizeof out)==sizeof in && !memcmp(in,out,sizeof in));
 errno=0; K(lgetxattr(s,a,out,sizeof out)==-1 && errno==ENODATA);
 const size_t names=strlen(a)+strlen(b)+2;
 K(listxattr(s,0,0)==(ssize_t)names);
 K(llistxattr(s,0,0)==0);
 errno=0;K(flistxattr(fd,out,1)==-1 && errno==ERANGE);
 K(flistxattr(fd,out,sizeof out)==(ssize_t)names);
 K(((strcmp(out,a)==0 && strcmp(out+strlen(a)+1,b)==0) ||
      (strcmp(out,b)==0 && strcmp(out+strlen(b)+1,a)==0)));
 K(llistxattr(p,out,sizeof out)==(ssize_t)names);
 K(lsetxattr(p,a,"y",1,XATTR_REPLACE)==0);
 K(getxattr(p,a,out,sizeof out)==1 && out[0]=='y');
 K(fsetxattr(fd,a,"z",1,XATTR_REPLACE)==0);
 K(getxattr(s,a,out,sizeof out)==1 && out[0]=='z');
 errno=0; K(fsetxattr(fd,a,in,sizeof in,-1)==-1 && errno==EINVAL);
 errno=0; K(fgetxattr(-1,a,out,sizeof out)==-1 && errno==EBADF);
 errno=0; K(fsetxattr(-1,a,in,sizeof in,0)==-1 && errno==EBADF);
 errno=0; K(flistxattr(-1,out,sizeof out)==-1 && errno==EBADF);
 errno=0; K(fremovexattr(-1,a)==-1 && errno==EBADF);
 K(removexattr(s,a)==0 && lremovexattr(p,b)==0);
 K(fsetxattr(fd,a,"-",1,0)==0 && fremovexattr(fd,a)==0 && listxattr(p,0,0)==0);
 errno=0; K(removexattr("does-not-exist",a)==-1 && errno==ENOENT);
 K(close(fd)==0 && unlink(s)==0 && unlink(p)==0);
 puts("all twelve xattr entry points, values, flags, lengths, errors and symlink policy");
 return 65;
}
