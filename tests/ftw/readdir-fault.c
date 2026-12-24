#define _XOPEN_SOURCE 700
#include <dirent.h>
#include <errno.h>
#include <ftw.h>
#include <sys/stat.h>
#include <unistd.h>
static int calls;
struct dirent *__wrap_readdir(DIR *d){
 (void)d;errno=EIO;return 0;
}
static int cb(const char *p,const struct stat *st,int k,struct FTW *f){
 if(!p || !st || k!=FTW_D || f->level!=0)return 91;
 ++calls;
 return 0;
}
int main(int n,char **args){
 (void)args;
 if(mkdir("root",0700)!=0)return 1;
 int r=nftw("root",cb,6,FTW_PHYS),e=errno;
 if(rmdir("root")!=0 || calls!=1)return 2;
 if(n>1){if(r!=-1 || e!=EIO)return 3;}
 else {if(r!=0 || e!=EIO)return 4;}
 return 69;
}
