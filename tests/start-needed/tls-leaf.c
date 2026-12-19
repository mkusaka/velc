#include <stdlib.h>
#include <stdint.h>
#include <unistd.h>
#include <dlfcn.h>
int startup_leaf_anchor=37;
/* Hidden local-dynamic storage. No cross-module TLS import or preemption. */
static __thread __attribute__((aligned(128))) int tls_leaf=73;
static __thread int * volatile tls_ptr=&startup_leaf_anchor;
static __thread unsigned char tls_empty[51];
static int initialized;
__attribute__((constructor)) static void establish(void){
 if(tls_leaf==73 && !((uintptr_t)&tls_leaf&127) && tls_ptr==&startup_leaf_anchor && !tls_empty[7])initialized=1;
 if(!initialized)_Exit(49);
 write(1,"L",1);
}
int startup_leaf_state(unsigned v){
 if(!initialized || tls_leaf!=73 || tls_ptr!=&startup_leaf_anchor || tls_empty[7]!=0)return 0;
 tls_leaf=(int)v;tls_empty[7]=1;return 1;
}
int startup_leaf_value(void){return tls_leaf;}
