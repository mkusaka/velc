#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
static int case_id;
static int seen_fd=-1;
static char file[18];
int __real_open(const char *,int,...);
int __real_mkstemp(char *);
int __real_unlink(const char *);
FILE *__real_fdopen(int,const char *);
int __wrap_open(const char *p,int f,...) {
 (void)p;
 if ((f&O_TMPFILE)!=O_TMPFILE) {
  if(f&O_CREAT){va_list ap;va_start(ap,f);unsigned mode=va_arg(ap,unsigned);va_end(ap);return __real_open(p,f,mode);}
  return __real_open(p,f);
 }
 errno=case_id==4?EMFILE:EOPNOTSUPP;
 return -1;
}
int __wrap_mkstemp(char *p) {
 strcpy(p,"owned-file_XXXXXX");
 seen_fd=__real_mkstemp(p);
 strcpy(file,p);
 return seen_fd;
}
int __wrap_unlink(const char *p) {
 if(case_id==3){errno=EACCES;return -1;}
 return __real_unlink(p);
}
FILE *__wrap_fdopen(int d,const char *m) {
 if(case_id==2){errno=ENOMEM;return 0;}
 return __real_fdopen(d,m);
}
int main(void) {
 case_id=1;FILE *p=tmpfile();
 if(!p || seen_fd<0 || access(file,F_OK)!=-1 || errno!=ENOENT || fclose(p)) return 101;
 case_id=2;
 if(tmpfile() || errno!=ENOMEM || fcntl(seen_fd,F_GETFD)!=-1 || errno!=EBADF || access(file,F_OK)!=-1) return 102;
 case_id=3;
 if(tmpfile() || errno!=EACCES || fcntl(seen_fd,F_GETFD)!=-1 || errno!=EBADF || __real_unlink(file)!=0) return 103;
 case_id=4;seen_fd=-1;
 if(tmpfile() || errno!=EMFILE || seen_fd!=-1) return 104;
 return 52;
}
