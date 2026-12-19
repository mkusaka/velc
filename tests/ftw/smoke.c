#define _XOPEN_SOURCE 700
#include <errno.h>
#include <fcntl.h>
#include <ftw.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
static unsigned n,depths,cycle,roots;
static int profile=0,cwd_check=0,abort_code=0;
static int cb(const char *p,const struct stat *s,int kind,struct FTW *lev) {
 if (lev->base<0 || lev->level<0 || (size_t)lev->base>strlen(p)) return 91;
 if(cwd_check) {
  char cwd[4096];const char *base=p+lev->base;
  char *r=getcwd(cwd,sizeof cwd);
  if(!r)return 92;
  char *dir=strrchr(cwd,'/');
  if(!dir)return 93;
  if(cwd_check==2 && strcmp(dir,"/fixture")!=0)return 94;
  if(cwd_check==1 && ((strcmp(base,"root")==0 && strcmp(dir,"/fixture")!=0) ||
     (strcmp(base,"folder")==0 && strcmp(dir,"/root")!=0) ||
     (strcmp(base,"deep")==0 && strcmp(dir,"/folder")!=0)))return 94;
 }
 ++n;depths+=(unsigned)lev->level;
 if(!lev->level){++roots;if(!(kind==FTW_D||kind==FTW_DP))return 90;}
 if(!strcmp(p+lev->base,"back"))++cycle;
 if((kind==FTW_D||kind==FTW_DP) && !S_ISDIR(s->st_mode))return 95;
 if(kind==FTW_F && !S_ISREG(s->st_mode))return 96;
 if(!cwd_check)printf("%s %d %d %d\n",p,kind,lev->base,lev->level);
 return abort_code;
}
static int plain(const char *p,const struct stat *s,int t){
 if(!p || !s || t<1 || t>7)return 97;
 ++n;return abort_code;
}
#define K(x) do {if(!(x)){fprintf(stderr,"line %d errno %d n=%u depths=%u cycle=%u roots=%u\n",__LINE__,errno,n,depths,cycle,roots);return 1;}}while(0)
static void reset(void){n=depths=cycle=roots=0;}
int main(int argc,char **argv){
 (void)argv;profile=argc>1;
 _Static_assert(sizeof(struct stat)==144 && sizeof(struct FTW)==8,"ABI");
 K(mkdir("fixture",0700)==0 && chdir("fixture")==0);
 K(mkdir("root",0700)==0 && mkdir("root/folder",0700)==0);
 int fd=open("root/folder/deep",O_CREAT|O_WRONLY|O_EXCL,0600);
 K(fd>=0 && close(fd)==0);
 K(symlink("folder/deep","root/alias")==0);
 K(symlink("missing","root/broken")==0);
 K(symlink(".","root/back")==0);
 K(nftw("root",cb,0,0)==0 && n==0);
 K(nftw("root",cb,64,FTW_PHYS)==0 && n==6 && roots==1 && cycle==1);
 reset();K(nftw("root/",cb,64,FTW_PHYS|FTW_DEPTH|FTW_MOUNT)==0 && n==6 && roots==1);
 reset();K(nftw("root",cb,64,FTW_MOUNT)==0 && n==6 && roots==1 && cycle==1);
 reset();K(nftw("root",cb,64,FTW_DEPTH)==0 && n==5 && roots==1 && cycle==0);
 reset();K(nftw("root",cb,1,FTW_PHYS)==0 && n==(unsigned)(profile?6:5));
 abort_code=37;reset();K(nftw("root",cb,64,FTW_PHYS)==37 && n==1);
 reset();K(ftw("root",plain,64)==37 && n==1);
 abort_code=0;reset();K(ftw("root",plain,64)==0 && n==6);
 errno=0;K(nftw("missing",cb,64,0)==-1 && errno==ENOENT);
 char big[4098]; memset(big,'x',sizeof big);big[4097]=0;
 errno=0;K(nftw(big,cb,64,0)==-1 && errno==ENAMETOOLONG);
 if(profile) {
  char before[4096],after[4096];K(getcwd(before,sizeof before)!=0);
  pid_t child=fork();K(child>=0);
  if(child==0) {
   cwd_check=1;reset();int r=nftw("root",cb,1,FTW_CHDIR|FTW_PHYS);
   if(r!=0 || n!=6 || !getcwd(after,sizeof after) || strcmp(before,after))_exit(99);
   _exit(0);
  }
  int st;K(waitpid(child,&st,0)==child && st==0);
  K(getcwd(after,sizeof after)!=0 && strcmp(before,after)==0);
 } else {
  char before[4096],after[4096];K(getcwd(before,sizeof before)!=0);
  pid_t child=fork();K(child>=0);
  if(child==0) {
   cwd_check=2;reset();int r=nftw("root",cb,1,FTW_CHDIR|FTW_PHYS);
   if(r!=0 || n!=5 || !getcwd(after,sizeof after) || strcmp(before,after))_exit(98);
   _exit(0);
  }
  int st;K(waitpid(child,&st,0)==child && st==0);
 }
 return 66;
}
