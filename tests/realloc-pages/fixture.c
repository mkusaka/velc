#define _GNU_SOURCE
#include <errno.h>
#include <malloc.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>
#define C(x) do{if(!(x)){fprintf(stderr,"realloc-pages %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static unsigned char byte(size_t i,unsigned k){return (unsigned char)((i*73+(i>>10)+k*11)&255);}
static int ordinary(void){
 const size_t lengths[]={65500,65504,65505,65536,127999,131072,262144,1048583,32777,2097183};
 for(unsigned k=0;k<8;k++){size_t old=lengths[k];unsigned char*p=0;if(k%2){p=malloc(old);}else{void *a=0;C(posix_memalign(&a,(size_t)16<<k,old)==0);p=a;}
 C(p!=NULL);for(size_t i=0;i<old;i++)p[i]=byte(i,k);
 for(unsigned j=0;j<sizeof lengths/sizeof *lengths;j++){
 size_t n=lengths[j];unsigned char*q=realloc(p,n);C(q!=NULL && !((uintptr_t)q%16));
 for(size_t i=0;i<(n<old?n:old);i++)C(q[i]==byte(i,k));
 for(size_t i=old;i<n;i++){q[i]=byte(i,k); }p=q;old=n;
 }free(p);}
 puts("large byte-prefix, shrink/regrow and original aligned allocations verified");return 0;
}
// Child-only kernel policy: no replace-fixed mappings and no external processes.
static int policy(int one,int two){
 typedef struct {uint16_t op;uint8_t jt,jf;uint32_t k;} I;
 I ins[]={{0x20,0,0,0},{0x15,1,0,(uint32_t)one},{0x15,0,1,(uint32_t)two},{0x06,0,0,0x0005000c},{0x06,0,0,0x7fff0000}};
 struct {unsigned short n;const I *p;} prog={5,ins};
 if(syscall(157,38,1,0,0,0)){return -1;}return (int)syscall(317,1,0,&prog);
}
static int forced(int mode){
 const size_t old=(1u<<20)+137,newsize=(4u<<20)+257;
 unsigned char*p=malloc(old);C(p && (uintptr_t)p%4096==32);
 for(size_t i=0;i<old;i++)p[i]=byte(i,3);
 uintptr_t prior=(uintptr_t)p,base=prior-32,span=(old+39+4095)&~(size_t)4095;
 void*want=(void*)(base+span);
 // Establish that growth in place is impossible, without replacing any mapping.
 void*guard=mmap(want,4096,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS|0x100000,-1,0);
 C(guard==want || (guard==MAP_FAILED&&errno==EEXIST));
 C(!policy(mode==1?25:9,mode==2?25:mode==1?25:9));errno=89;
 unsigned char*q=realloc(p,newsize);
 if(mode==2){C(!q&&errno==ENOMEM&&malloc_usable_size(p)==old);for(size_t i=0;i<old;i++)C(p[i]==byte(i,3));free(p);}
 else{C(q&&(uintptr_t)q!=prior&&errno==89&&malloc_usable_size(q)==newsize);
 for(size_t i=0;i<old;i++){C(q[i]==byte(i,3));}q[newsize-1]=1;free(q);}
 if(guard==want){C(!munmap(guard,4096));}return 0;
}
int main(int n,char**v){(void)v;if(n==1)return ordinary();for(int k=0;k<3;k++){int st;pid_t p=fork();C(p>=0);if(!p)_Exit(forced(k));C(waitpid(p,&st,0)==p&&WIFEXITED(st)&&WEXITSTATUS(st)==0);}return 0;}
