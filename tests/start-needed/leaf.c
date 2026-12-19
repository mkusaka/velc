#include <unistd.h>
#include <errno.h>
int startup_cell=11;
static int initialized;
__attribute__((constructor)) static void add(void){initialized=1;write(1,"l",1);}
__attribute__((destructor)) static void finish(void){write(1,"L",1);}
int startup_value(void){errno=123;return initialized+startup_cell;}
