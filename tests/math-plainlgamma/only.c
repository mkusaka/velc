#define _GNU_SOURCE
#include <math.h>
#include <stdio.h>
extern int LGAMMA_STORAGE;
int main(void) {
  volatile int *p=&LGAMMA_STORAGE;
  printf("initial %d\n",*p);
  *p=53;
  int s=0;
  volatile double r=lgamma_r(-0.5,&s);
  printf("reentrant %a %d %d\n",r,s,*p);
  r=lgamma(-0.5);
  printf("plain %a %d\n",r,*p);
  return 0;
}
