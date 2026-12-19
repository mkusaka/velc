#define _GNU_SOURCE
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <dlfcn.h>
#include <string.h>
/* Aligned executable initial-exec and a plainly zeroed neighbor. */
__thread __attribute__((aligned(256),tls_model("initial-exec"))) int aligned=19;
__thread __attribute__((tls_model("initial-exec"))) int zero;
static int local_tests(void) {
 return aligned==19 && zero==0 && !((uintptr_t)&aligned&255) &&
     (uintptr_t)&aligned<(uintptr_t)__builtin_thread_pointer() &&
     (uintptr_t)&zero<(uintptr_t)__builtin_thread_pointer();
}
static void *test(void *p) {
 (void)p;
 if(!local_tests())return (void *)(uintptr_t)1;
 aligned=99;zero=17;
 return 0;
}
int main(int argc,char **argv) {
 if (!local_tests())return 90;
 aligned=80;zero=42;
 pthread_t t[6];
 for(unsigned i=0;i<6;i++)if(pthread_create(&t[i],0,test,0))return 91;
 for(unsigned i=0;i<6;i++){void *r=0;if(pthread_join(t[i],&r)||r)return 92;}
 if(aligned!=80 || zero!=42)return 93;
 if(argc==2){
   if(strcmp(argv[1],"plugin"))return 94;
   void *h=dlopen("./plugin-ie.so",RTLD_NOW|RTLD_LOCAL);
   if(h){dlclose(h);return 95;}
 }
 return 0;
}
