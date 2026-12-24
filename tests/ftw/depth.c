#define _XOPEN_SOURCE 700
#include <stdio.h>
#include <errno.h>
#include <string.h>
#include <unistd.h>
#include <sys/stat.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <ftw.h>
static int seen,maxdepth;
static int cb(const char *p,const struct stat *s,int k,struct FTW *f){
 if(!p||!s||(k!=FTW_D&&k!=FTW_DP))return 12;
 ++seen;if(f->level>maxdepth)maxdepth=f->level;return 0;
}
int main(int argc,char **argv){
 (void)argv;
 char p[256]="root";
 if(mkdir(p,0700)!=0)return 2;
 for(int i=0;i<64;i++){strcat(p,"/d");if(mkdir(p,0700)!=0)return 3;}
 pid_t x=fork();
 if(x<0)return 4;
 if(x==0){
   struct rlimit lim;
   if(getrlimit(RLIMIT_NOFILE,&lim)!=0 || lim.rlim_cur<4)_exit(5);
   lim.rlim_cur=4;
   if(setrlimit(RLIMIT_NOFILE,&lim)!=0)_exit(6);
   int r=nftw("root",cb,256,FTW_DEPTH|FTW_PHYS);
   if(argc>1){if(r!=0 || seen!=65 || maxdepth!=64)_exit(7);}
   else if(r!=-1 || errno!=EMFILE)_exit(8);
   _exit(0);
 }
 int st;
 if(waitpid(x,&st,0)!=x || st!=0)return st?WEXITSTATUS(st):8;
 for(int i=64;i>=0;i--){
   if(rmdir(p)!=0)return 9;
   char *slash=strrchr(p,'/');if(slash)*slash=0;
 }
 return 68;
}
