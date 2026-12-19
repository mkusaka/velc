#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>
extern int __cxa_atexit(void (*)(void *),void *,void*);
static void c(char v){if(write(1,&v,1)!=1)_Exit(122);}
static void a(void){c('A');}static void b(void){c('B');}static void q(void){c('Q');}
static void bad(void){_Exit(95);}static void insert(void){c('I');if(at_quick_exit(b))_Exit(96);}
static void inner(void){c('I');quick_exit(44);}
static char full[256];
static unsigned char seen[8][70];static int after[8];static atomic_uint go,jobs;static pthread_t helper;
static void record(void *v){uintptr_t i=(uintptr_t)v;unsigned t=i/70,n=i%70;
 if(t>=8||seen[t][n]||after[t]!=(int)n+1)_Exit(82);seen[t][n]=1;after[t]=(int)n;}
static void verify(void){for(int i=0;i<8;i++)for(int k=0;k<70;k++)if(!seen[i][k])_Exit(83);c('V');}
static void *reg(void *p){unsigned id=(unsigned)(uintptr_t)p;while(!atomic_load_explicit(&go,memory_order_acquire)){}
 for(int i=0;i<70;i++)if(__cxa_atexit(record,(void*)(uintptr_t)(id*70+i),0))return (void*)(uintptr_t)1;return 0;}
static void *manyq(void *p){(void)p;while(!atomic_load_explicit(&go,memory_order_acquire)){}
 for(int i=0;i<8;i++)if(at_quick_exit(q)==0)atomic_fetch_add(&jobs,1);return 0;}
static int team(void *(*work)(void*)){pthread_t t[8];for(uintptr_t i=0;i<8;i++)if(pthread_create(&t[i],0,work,(void*)i))return 1;
 atomic_store_explicit(&go,1,memory_order_release);for(int i=0;i<8;i++){void*r=0;if(pthread_join(t[i],&r)||r)return 1;}return 0;}
static void *later(void *p){(void)p;while(!atomic_load_explicit(&go,memory_order_acquire)){}return (void*)(uintptr_t)(atexit(b)!=0);}
static void wait_register(void){c('I');atomic_store_explicit(&go,1,memory_order_release);void*r=0;if(pthread_join(helper,&r)||r)_Exit(86);}
int main(int ac,char **av){
 if(ac!=2)return 81;
 switch(av[1][0]){
 case 'r': if(setvbuf(stdout,full,_IOFBF,sizeof full))return 112;if(atexit(bad)||at_quick_exit(a)||at_quick_exit(insert))return 91;fputs("never flushed",stdout);quick_exit(43);
 case 'x': if(at_quick_exit(a)||at_quick_exit(inner))return 92;quick_exit(99);
 case 'n': for(int i=0;i<8;i++)after[i]=70;if(atexit(verify)||team(reg))return 93;return 40;
 case 'q': if(team(manyq)||atomic_load(&jobs)!=32)return 94;errno=155;if(at_quick_exit(bad)!=-1||errno!=155)return 95;quick_exit(41);
 case 'l': if(atexit(a)||pthread_create(&helper,0,later,0)||atexit(wait_register))return 96;return 42;
 case 'f': if(at_quick_exit(a))return 97;{pid_t pid=fork();if(pid<0)return 98;if(!pid){if(at_quick_exit(b))_Exit(99);quick_exit(55);}
   int s;if(waitpid(pid,&s,0)!=pid||!WIFEXITED(s)||WEXITSTATUS(s)!=55)return 100;if(at_quick_exit(q))return 101;quick_exit(54);}
 default:return 103;
 }}
