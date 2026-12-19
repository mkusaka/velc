#define _GNU_SOURCE
#include <dlfcn.h>
#include <sys/stat.h>
#include <unistd.h>
#include <stdio.h>
extern int link_value_0(void);
static int saved;
__attribute__((constructor)) static void init(void){saved=link_value_0();write(1,"(",1);}
__attribute__((destructor)) static void finish(void){write(1,")",1);}
int main(int argc,char **av){
 if(argc!=N+1 || saved!=N || link_value_0()!=N)return 2;
 for(int i=0;i<N;i++){
   char name[40];snprintf(name,sizeof name,"link_value_%d",i);
   int (*fun)(void)=(int(*)(void))dlsym(RTLD_DEFAULT,name);
   struct stat real,observed;Dl_info info;
   if(!fun || fun()!=N-i || !dladdr((void*)fun,&info) || stat(av[i+1],&real) || stat(info.dli_fname,&observed) || real.st_dev!=observed.st_dev || real.st_ino!=observed.st_ino)return 3;
 }
 write(1,"!",1);return 0;
}
