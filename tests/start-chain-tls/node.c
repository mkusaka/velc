#include <stdint.h>
#include <stddef.h>
#define PASTE2(a,b) a##b
#define PASTE(a,b) PASTE2(a,b)
#define NAME(a) PASTE(a,ID)
extern int anchor;
#if ID == 0
#define AL 64
#else
#define AL 256
#endif
#if ID != 1
#if defined(WEAK_FIXTURE) && ID==2
__attribute__((weak)) _Thread_local _Alignas(AL) int initialized=ID+11;
#else
static _Thread_local _Alignas(AL) int initialized=ID+11;
#endif
static _Thread_local int zero;
static _Thread_local int *volatile reference=&anchor;
int NAME(gate)(int stamp,uintptr_t *address) {
 if(initialized!=ID+11 || zero!=0 || reference!=&anchor || *reference!=17 || (uintptr_t)&initialized%AL) return 1;
 initialized=stamp+ID;zero=stamp+99;*address=(uintptr_t)&initialized;return 0;
}
int NAME(seen)(int stamp) {return initialized==stamp+ID && zero==stamp+99;}
#endif
#if ID < 2
extern int PASTE(depth,CHILD)(void);
int NAME(depth)(void) {return 1+PASTE(depth,CHILD)();}
#else
int NAME(depth)(void){return 1;}
#endif
