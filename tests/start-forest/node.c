#include <unistd.h>
#define CAT1(a,b) a##b
#define CAT(a,b) CAT1(a,b)
extern void record(int);
int first_provider(void){return ID+30;}
static int (*volatile pick)(void)=first_provider;
int CAT(which,ID)(void){return pick();}
#ifdef CHILD
extern int CAT(value,CHILD)(void);
int CAT(value,ID)(void){return 1+CAT(value,CHILD)();}
#else
int CAT(value,ID)(void){return 1;}
#endif
__attribute__((constructor)) static void init(void){record(ID);}
__attribute__((destructor)) static void fini(void){const char s=(char)('A'+ID);if(write(1,&s,1)!=1)_exit(73);}
