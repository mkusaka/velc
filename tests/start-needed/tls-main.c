#define _GNU_SOURCE
#include <stddef.h>
#include <pthread.h>
#include <stdint.h>
#include <unistd.h>
#include <stdlib.h>
#include <dlfcn.h>
#include <sys/stat.h>
extern int startup_leaf_anchor, startup_leaf_state(unsigned), startup_leaf_value(void);
static int main_anchor=91;
#ifndef LEAF_ONLY
#define IE __attribute__((tls_model("initial-exec")))
__thread IE __attribute__((aligned(256))) int tls_main=19;
__thread IE int *tls_app_ptr=&main_anchor, *tls_dso_ptr=&startup_leaf_anchor;
__thread IE unsigned char tls_zero[13];
static int test_initial(void){return !((uintptr_t)&tls_main&255) && tls_main==19 && !tls_zero[12] &&
  tls_app_ptr==&main_anchor && *tls_app_ptr==91 && tls_dso_ptr==&startup_leaf_anchor && *tls_dso_ptr==37;}
#else
static int test_initial(void){return main_anchor==91;}
#endif
__attribute__((constructor)) static void establish(void){
 if(!test_initial() || !startup_leaf_state(99))_Exit(39);
#ifndef LEAF_ONLY
 tls_main=64;tls_zero[12]=7;tls_app_ptr=0;tls_dso_ptr=0;
#endif
 write(1,"M",1);
}
static void *thread_main(void *arg){
 unsigned i=(unsigned)(uintptr_t)arg;
 if(!test_initial()||!startup_leaf_state(i)||startup_leaf_value()!=(int)i)return (void*)(uintptr_t)1;
#ifndef LEAF_ONLY
 tls_main=(int)i;tls_zero[12]=1;
#endif
 return 0;
}
int main(int argc,char **argv){
 if(argc!=2||startup_leaf_value()!=99)return 2;
 Dl_info info;struct stat a,b;
 if(!dladdr((void*)startup_leaf_state,&info)||stat(info.dli_fname,&a)||stat(argv[1],&b)||
 a.st_dev!=b.st_dev||a.st_ino!=b.st_ino)return 3;
 pthread_t t[6];for(size_t i=0;i<6;i++)if(pthread_create(t+i,0,thread_main,(void*)(uintptr_t)(i+400)))return 4;
 for(int i=0;i<6;i++){void*r=0;if(pthread_join(t[i],&r)||r)return 5;}
 if(startup_leaf_value()!=99)return 6;
#ifndef LEAF_ONLY
 if(tls_main!=64||tls_zero[12]!=7||tls_app_ptr||tls_dso_ptr)return 7;
#endif
 write(1,"T",1);return 0;
}
