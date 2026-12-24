#define _GNU_SOURCE
#include <sys/statfs.h>
#include <sys/statvfs.h>
#include <sys/stat.h>
#include <fcntl.h>
#include <errno.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#define C(x,n) do{if(!(x))return n;}while(0)
_Static_assert(sizeof(struct statfs)==120 && _Alignof(struct statfs)==8,"statfs LP64");
_Static_assert(offsetof(struct statfs,f_fsid)==56 && offsetof(struct statfs,f_flags)==80,"statfs offsets");
_Static_assert(sizeof(struct statvfs)==112 && _Alignof(struct statvfs)==8 && offsetof(struct statvfs,f_type)==88,"statvfs LP64");
static int same_fs(const struct statfs *a,const struct statfs *b) {
 return a->f_type==b->f_type && a->f_bsize==b->f_bsize && a->f_frsize==b->f_frsize &&
 a->f_flags==b->f_flags && a->f_namelen==b->f_namelen && !memcmp(&a->f_fsid,&b->f_fsid,sizeof(a->f_fsid));
}
static int sane(const struct statfs *a){return a->f_blocks>=a->f_bfree && a->f_blocks>=a->f_bavail && a->f_files>=a->f_ffree;}
static int mapped(const struct statfs *a,const struct statvfs *b){
 return a->f_bsize==b->f_bsize && (a->f_frsize?a->f_frsize:a->f_bsize)==b->f_frsize &&
  a->f_namelen==b->f_namemax && a->f_flags==b->f_flag && (unsigned)a->f_type==b->f_type &&
  (unsigned long)a->f_fsid.__val[0]==b->f_fsid && b->f_ffree==b->f_favail &&
  b->f_blocks>=b->f_bfree && b->f_blocks>=b->f_bavail && b->f_files>=b->f_ffree;
}
int main(void) {
 struct statfs a,b;
 struct statvfs va,vb;
 int fd=open(".",O_RDONLY|O_DIRECTORY),p=open(".",O_PATH|O_DIRECTORY);
 C(fd>=0 && p>=0,101);
 C(statfs(".",&a)==0 && fstatfs(fd,&b)==0 && same_fs(&a,&b) && sane(&a) && sane(&b),102);
 C(fstatfs(p,&b)==0 && same_fs(&a,&b),103);
 C(statvfs(".",&va)==0 && fstatvfs(fd,&vb)==0 && mapped(&a,&va) && mapped(&a,&vb),104);
 for(unsigned i=0;i<5;i++)C(va.__reserved[i]==0 && vb.__reserved[i]==0,105);
 memset(&b,0x68,sizeof(b));C(fstatfs(-1,&b)==-1 && errno==EBADF,106);
 for(size_t i=0;i<sizeof(b);i++)C(((unsigned char *)&b)[i]==0,107);
 memset(&b,0x68,sizeof(b));C(statfs("absent",&b)==-1 && errno==ENOENT,108);
 for(size_t i=0;i<sizeof(b);i++)C(((unsigned char *)&b)[i]==0,109);
 memset(&vb,0x68,sizeof(vb));C(fstatvfs(-1,&vb)==-1 && errno==EBADF,110);
 for(size_t i=0;i<sizeof(vb);i++)C(((unsigned char *)&vb)[i]==0x68,111);
 C(statvfs("absent",&vb)==-1 && errno==ENOENT,112);
 int f=openat(fd,"ours",O_CREAT|O_EXCL|O_WRONLY,0600);
 C(f>=0 && close(f)==0 && symlinkat("absent",fd,"dangling")==0,113);
 C(faccessat(fd,"ours",F_OK,0)==0 && faccessat(fd,"ours",R_OK,AT_EACCESS)==0 &&
   eaccess("ours",F_OK)==0 && euidaccess("ours",F_OK)==0,114);
 C(faccessat(fd,"dangling",F_OK,AT_SYMLINK_NOFOLLOW)==0 &&
   faccessat(fd,"dangling",F_OK,0)==-1 && errno==ENOENT,115);
 C(faccessat(-1,"ours",F_OK,0)==-1 && errno==EBADF,116);
 C(faccessat(fd,"ours",F_OK,-1)==-1 && errno==EINVAL,117);
 C(faccessat(p,"ours",F_OK,0)==0 && close(p)==0 && close(fd)==0,118);
 printf("%llx %llu %llu %llx %llu\n",(unsigned long long)a.f_type,(unsigned long long)a.f_bsize,
 (unsigned long long)va.f_frsize,(unsigned long long)a.f_flags,(unsigned long long)a.f_namelen);
 return 56;
}
