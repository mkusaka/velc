#include <pthread.h>
#include <stdlib.h>
#include <errno.h>
#include <unistd.h>
#include <sys/wait.h>
/* The library's own allocator: a malloc of the program is not called, as in musl. */
static int deny,seen,control;
void *registry_allocate(size_t n){if(deny){deny=0;if(!control){errno=ENOMEM;return NULL;}}return malloc(n);}
static void good(void){seen++;}
static void bad(void){_exit(91);}
int main(int argc,char **argv){(void)argv;control=argc>1;if(pthread_atfork(good,good,good))return 1;deny=1;if(pthread_atfork(bad,bad,bad)!=ENOMEM || deny)return 2;
 pid_t p=fork();if(p<0)return 3;if(!p)_exit(seen!=2);int s;return waitpid(p,&s,0)!=p||s||seen!=2;}
