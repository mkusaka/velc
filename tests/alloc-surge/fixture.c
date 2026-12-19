#define _GNU_SOURCE
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <unistd.h>
#include <sys/resource.h>
#include <sys/wait.h>
enum { LIVE=160010 };
static unsigned char *a[LIVE],*b[LIVE];
static unsigned char value(unsigned i,unsigned j,unsigned k) {return (unsigned char)(i*43u+j*17u+k*91u);}
static int run(void) {
 struct rlimit rr;if(getrlimit(RLIMIT_AS,&rr))return 1;
 rlim_t cap=128u*1024u*1024u;if(rr.rlim_cur>cap){rr.rlim_cur=cap;if(setrlimit(RLIMIT_AS,&rr))return 2;}
 for(unsigned i=0;i<LIVE;i++) {
  a[i]=malloc(32); b[i]=malloc(40);if(!a[i]||!b[i])return 3;
  for(unsigned j=0;j<32;j++)a[i][j]=value(i,j,1);
  for(unsigned j=0;j<40;j++)b[i][j]=value(i,j,2);
 }
 pid_t child=fork();if(child<0)return 4;
 if(!child) {
  for(unsigned i=0;i<LIVE;i+=97) {
   if(a[i][0]!=value(i,0,1)||b[i][39]!=value(i,39,2))_Exit(7);
   free(a[i]);free(b[i]);a[i]=calloc(1,40);if(!a[i]||a[i][17]!=0)_Exit(8);free(a[i]);
  }
  _Exit(0);
 }
 int status;if(waitpid(child,&status,0)!=child||!WIFEXITED(status)||WEXITSTATUS(status))return 5;
 for(unsigned i=LIVE;i--;) {
  for(unsigned j=0;j<32;j++)if(a[i][j]!=value(i,j,1))return 6;
  for(unsigned j=0;j<40;j++)if(b[i][j]!=value(i,j,2))return 7;
  free(b[i]);free(a[i]);
 }
 for(unsigned i=0;i<1000;i++){unsigned char *p=calloc(1,40);if(!p||p[39]!=0)return 8;free(p);}
 return 0;
}
int main(void){int e=run();if(e){fprintf(stderr,"allocation surge check %d\n",e);return e;}puts("320020 live small allocations under 128 MiB, payload and fork snapshot retained");return 0;}
