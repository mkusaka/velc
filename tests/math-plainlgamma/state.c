#define _GNU_SOURCE
#include <math.h>
#include <stdio.h>
extern int __signgam;
static int get_weak(void) { return *(volatile int *)&signgam; }
static int get_strong(void) { return *(volatile int *)&__signgam; }
int main(void){
 int out=94;
 printf("initial %d %d %d\n",get_weak(),get_strong(),&signgam==&__signgam);
 *(volatile int *)&signgam=77;
 printf("write-weak %d %d\n",get_weak(),get_strong());
 *(volatile int *)&__signgam=29;
 printf("write-strong %d %d\n",get_weak(),get_strong());
 double d=lgamma(-0.5);
 printf("plain64 %a %d %d\n",d,get_weak(),get_strong());
 float f=lgammaf(-1.5f);
 printf("plain32 %a %d %d\n",f,get_weak(),get_strong());
 d=lgamma_r(-0.5,&out);
 printf("reentrant64 %a %d %d %d\n",d,out,get_weak(),get_strong());
 f=lgammaf_r(-2.5f,&out);
 printf("reentrant32 %a %d %d %d\n",f,out,get_weak(),get_strong());
 return 0;
}
