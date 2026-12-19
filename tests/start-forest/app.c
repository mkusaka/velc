#define _GNU_SOURCE
#include <dlfcn.h>
#include <link.h>
#include <unistd.h>
#include <string.h>
#include <stdlib.h>
#include <stdio.h>
#include <sys/stat.h>
static char init[16],order[16];static unsigned ninit,norder;
void record(int a){if(ninit>=8)_exit(30);init[ninit++]=(char)('a'+a);}
static int visit(struct dl_phdr_info*p,size_t len,void*x){(void)len;(void)x;
 const char*s=p->dlpi_name?strstr(p->dlpi_name,"libforest"):NULL;
 if(s){if(norder>=8||s[9]<'0'||s[9]>'7')_exit(31);order[norder++]=(char)('a'+s[9]-'0');}return 0;}
int main(int argc,char **argv){
 if(argc!=4+N||strcmp(init,argv[1]))return 12;
 dl_iterate_phdr(visit,NULL);if(strcmp(order,argv[2]))return 13;
 for(int i=0;i<N;++i){
  char n[]="value0",w[]="which0";n[5]+=(char)i;w[5]+=(char)i;
  int(*v)(void)=(int(*)(void))dlsym(RTLD_DEFAULT,n);
  int(*q)(void)=(int(*)(void))dlsym(RTLD_DEFAULT,w);
  if(!v||!q||v()!=argv[3][i]-'0'||q()!=30+(argv[2][0]-'a'))return 14;
  Dl_info info;struct stat a,b;if(!dladdr(v,&info)||stat(info.dli_fname,&a)||stat(argv[4+i],&b)||a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)return 15;
 }
 if(write(1,init,ninit)!=(ssize_t)ninit ||write(1,":",1)!=1 ||write(1,order,norder)!=(ssize_t)norder ||write(1,"|",1)!=1)return 16;
 return 0;
}
