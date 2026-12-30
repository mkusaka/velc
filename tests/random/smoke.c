#define _XOPEN_SOURCE 700
#include <errno.h>
#include <stdint.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>
#define C(x,n) do{if(!(x))return n;}while(0)
static uint64_t hash=14695981039346656037ULL;
static void push(uint32_t x){hash^=x;hash*=1099511628211ULL;}
static uint32_t word(const void *p){uint32_t n;memcpy(&n,p,4);return n;}
static int degree(size_t n){return n<32?0:n<64?7:n<128?15:n<256?31:63;}
static void *draw(void *arg){
 uint64_t sum=0;
 for(unsigned i=0;i<8192;i++)sum+=(unsigned)random();
 *(uint64_t *)arg=sum;
 return NULL;
}
int main(void){
 const unsigned seeds[]={0,1,2,0x7fffffff,0xffffffff,0x8f1ab1};
 for(unsigned b=0;b<500;b++){long n=random();C(n>=0 && n<=0x7fffffff,100);push(n);}
 for(unsigned r=0;r<sizeof(seeds)/sizeof(seeds[0]);r++) {
  for(unsigned bytes=0;bytes<270;bytes++){
   _Alignas(16) unsigned char mainbuf[272],other[128];
   memset(mainbuf,0x71,sizeof(mainbuf));memset(other,0x38,sizeof(other));
   char *a=(char *)mainbuf+1,*b=(char *)other;
   errno=177;
   char *old=initstate(seeds[r],a,bytes);
   if(bytes<8){C(!old && errno==177 && mainbuf[1]==0x71,101);continue;}
   C(old && errno==177,102);
   unsigned n=degree(bytes);
   C(word(a)>>16==n,103);
   for(unsigned j=0;j<400;j++)push((unsigned)random());
   char *now=initstate(seeds[r]+1,b,sizeof(other));C(now==a,104);
   uint32_t folded=word(a);
   C(folded>>16==n && (!n || (((folded>>8)&255)<n && (folded&255)<n)),105);
   C(mainbuf[0]==0x71,106);
   unsigned footprint=n?(n+1)*4:8;
   for(unsigned j=footprint+1;j<sizeof(mainbuf);j++)C(mainbuf[j]==0x71,107);
   for(unsigned j=0;j<footprint;j++)push(mainbuf[j+1]);
   for(unsigned j=0;j<41;j++)push(random());
   C(setstate(a)==b && setstate(a)==a,108);
   for(unsigned j=0;j<89;j++)push(random());
   C(setstate(b)==a,109);
   for(unsigned j=0;j<51;j++)push(random());
   srandom(seeds[r]);
   for(unsigned j=0;j<77;j++)push(random());
   C(setstate(old)==b,110);
  }
 }
 /* Private, single-threaded normal fork. Predict the entire child sequence
    from a sacrificial byte-copy of a saved state across all five degrees;
    parent and child may both read/write their own private COW image. */
 const unsigned sizes[]={8,32,64,128,256};
 for(unsigned z=0;z<sizeof(sizes)/sizeof(sizes[0]);z++){
  _Alignas(16) char live[256]={0},clone[256]={0};
  char *old=initstate(seeds[z],live,sizes[z]); C(old,111);
  for(unsigned j=0;j<73;j++)(void)random();
  C(setstate(old)==live,112);
  memcpy(clone,live,sizes[z]);
  C(setstate(clone)==old,113);
  long expected[91];for(unsigned j=0;j<91;j++)expected[j]=random();
  C(setstate(live)==clone,114);
  pid_t kid=fork(); C(kid>=0,115);
  if(kid==0){
   for(unsigned j=0;j<91;j++)if(random()!=expected[j])_exit(116);
   _exit(0);
  }
  int status;C(waitpid(kid,&status,0)==kid && WIFEXITED(status) && WEXITSTATUS(status)==0,117);
  for(unsigned j=0;j<91;j++){long actual=random(); C(actual==expected[j],118);push(actual);}
  C(setstate(old)==live,119);
 }
 /* Cross the first creation with a live sequence, then fork after join. */
 uint64_t a,b,c,d;
 srandom(17);draw(&a);draw(&b);long next=random(),following=random();
 srandom(17);
 pthread_t peer;C(!pthread_create(&peer,NULL,draw,&c),120);
 draw(&d);C(!pthread_join(peer,NULL),121);
 C(a+b==c+d,122);
 pid_t child=fork();C(child>=0,123);
 if(child==0){
  /* A draw alone bypasses the gate. A second fork must close it again. */
  pid_t grandchild=fork();
  if(grandchild<0)_exit(1);
  if(grandchild==0)_exit(random()!=next);
  int result;
  if(waitpid(grandchild,&result,0)!=grandchild || result!=0)_exit(2);
  _exit(random()!=next);
 }
 int status;C(waitpid(child,&status,0)==child && status==0,124);
 C(random()==next,125);
 /* Joining does not reset threaded mode. Check release and the next draw
    on each path, restoring the original ring before the buffers expire. */
 _Alignas(16) char first[128]={0},second[128]={0};
 char *original=initstate(41,first,sizeof first);C(original,126);
 long expected[4];for(unsigned j=0;j<4;j++)expected[j]=random();
 srandom(41);C(random()==expected[0],127);
 C(setstate(first)==first,128);C(random()==expected[1],129);
 errno=177;C(!initstate(99,second,7) && errno==177,130);
 C(random()==expected[2],131);
 C(initstate(41,second,sizeof second)==first,132);C(random()==expected[0],133);
 C(setstate(first)==second,134);C(random()==expected[3],135);
 C(setstate(original)==first,136);C(random()==following,137);
 printf("%016llx\n",(unsigned long long)hash);
 return 59;
}
