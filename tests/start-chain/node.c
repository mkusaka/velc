#include <unistd.h>
#define JOIN_(a,b) a##b
#define JOIN(a,b) JOIN_(a,b)
static int initialized;
// Default bindings in all DSOs collide intentionally. A real relocation in
// every tier must select the global definition provided by the top DSO.
int scope_rank(void){return ID+10;}
static int (*volatile rank_fn)(void)=scope_rank;
#ifndef LEAF
extern int JOIN(link_value_,CHILD)(void);
#endif
__attribute__((constructor)) static void boot(void){
#ifdef LEAF
 initialized=1;
#else
 initialized=JOIN(link_value_,CHILD)()+1;
#endif
 if(rank_fn()!=10)initialized=-100;
 char c='a'+ID;write(1,&c,1);
}
__attribute__((destructor)) static void end(void){char c='A'+ID;write(1,&c,1);}
int JOIN(link_value_,ID)(void){return initialized;}
