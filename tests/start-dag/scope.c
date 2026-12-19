#define _GNU_SOURCE
#include <unistd.h>
#include <stdio.h>
#include <dlfcn.h>
#include <link.h>
#include <string.h>
#include <stdlib.h>
#include <sys/stat.h>
static char init[16],scope[16];static unsigned used,seen;
void record(int id){if(used>=8)_Exit(40);init[used++]=(char)('a'+id);}
static int visit(struct dl_phdr_info *p,size_t n,void*x){
 (void)n;(void)x;const char*s=strstr(p->dlpi_name?p->dlpi_name:"","libforest");
 if(s){if(seen>=8 || s[9]<'0'||s[9]>'7')_Exit(41);scope[seen++]=(char)('a'+s[9]-'0');}return 0;
}
int main(int argc,char**argv){
 if(argc!=3+4*N||strcmp(init,argv[1]))return 42;
 dl_iterate_phdr(visit,NULL);if(strcmp(scope,argv[2]))return 43;
 for(unsigned i=0;i<N;i++){
  char value[]="value0",which[]="which0";value[5]+=(char)i;which[5]+=(char)i;
  int (*v)(void)=(int(*)(void))dlsym(RTLD_DEFAULT,value),(*q)(void)=(int(*)(void))dlsym(RTLD_DEFAULT,which);
  if(!v||!q||v()!=atoi(argv[3+i])||q()!=argv[2][0]-'a')return 44;
  Dl_info info;struct stat a,b;const char*path=argv[3+3*N+i];
  if(!dladdr(v,&info)||stat(info.dli_fname,&a)||stat(path,&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)return 45;
  void *h=dlopen(path,RTLD_NOW|RTLD_NOLOAD);if(!h)return 46;
  unsigned mask=(unsigned)atoi(argv[3+N+i]);
  for(unsigned j=0;j<N;j++){
   char sym[]="graph_owner0";sym[11]+=(char)j;void *p=dlsym(h,sym);
   if((p!=NULL)!=!!(mask&(1u<<j)))return 47;
   if(p && (!dladdr(p,&info)||stat(info.dli_fname,&a)||stat(argv[3+3*N+j],&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino))return 48;
  }
  int expected=atoi(argv[3+2*N+i]);int (*ranked)(void)=(int(*)(void))dlsym(h,"ranked_provider");
  if((expected<0)!=(ranked==NULL)||(ranked && ranked()!=expected))return 51;
  if(ranked && (!dladdr((void*)ranked,&info)||stat(info.dli_fname,&a)||
      stat(argv[3+3*N+expected],&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino))return 52;
  if(dlclose(h))return 49;
 }
 if(write(1,init,used)!=(ssize_t)used||write(1,":",1)!=1||write(1,scope,seen)!=(ssize_t)seen||write(1,"|",1)!=1)return 50;
 return 0;
}
