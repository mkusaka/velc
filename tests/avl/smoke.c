#define _GNU_SOURCE 1
#include <search.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#ifndef VELC_AVL_NO_FAULT
extern void *__real_malloc(size_t);
static int fault;
void *__wrap_malloc(size_t n){if(fault){fault=0;errno=ENOMEM;return 0;}return __real_malloc(n);}
#endif
static uint64_t digest=1469598103934665603ULL,observations,walks;
static void mix(uint64_t x){digest=(digest^x)*1099511628211ULL;++observations;}
static int keys[520],last,wanted,vis,kind,used[520];
static uintptr_t parent[100],expect_parent;
static int compare(const void *a,const void *b){int x=*(const int*)a,y=*(const int*)b;return(x>y)-(x<y);}
static const void *answers[96];
static unsigned at, expected;
static int record(const void *a,const void *b){
 if(at==sizeof answers/sizeof *answers)_Exit(77);
 answers[at++]=b;return compare(a,b);
}
static int replay(const void *a,const void *b){
 if(at>=expected||answers[at++]!=b)_Exit(78);
 return compare(a,b);
}
static void compare_paths(void){
 void *root=0;
 for(int i=0;i<30;i+=2)if(!tsearch(keys+i,&root,compare))_Exit(79);
 for(int i=0;i<30;i++){
  at=0;void *old=tfind(keys+i,&root,record);expected=at;
  at=0;void *p=tsearch(keys+i,&root,replay);
  if(!p||(old&&p!=old)||*(int**)p!=keys+i||at!=expected)_Exit(80);
 }
 tdestroy(root,0);
}
static void visit(const void *p,VISIT v,int d){
 int k=**(int*const*)p;
 if(d<0||d>95||k<0||k>=520||!used[k])_Exit(61);
 mix((uint64_t)(k*800+d*4+v));
 if(v==preorder||v==leaf){if(k==wanted)expect_parent=d?parent[d-1]:0;parent[d]=(uintptr_t)p;}
 if(v==postorder||v==leaf){if(k<=last)_Exit(62);last=k;++vis;}
 ++walks;
}
static void release(void *ptr){int k=*(int*)ptr;if(k<0||k>=520||!used[k])_Exit(63);used[k]=0;mix(0x300000+k);kind++;}
static void inspect(void *root,int count){last=-1;vis=0;twalk(root,visit);if(vis!=count)_Exit(64);}
static void run(const int *seq,int n,int rm){
 void *root=0;int count=0;memset(used,0,sizeof used);
 for(int i=0;i<n;i++){int k=seq[i];errno=41;void *p=tsearch(keys+k,&root,compare);
  if(!p||*(int**)p!=keys+k||errno!=41||used[k])_Exit(65);
  used[k]=1;++count;int dup=k;if(tsearch(&dup,&root,compare)!=p||tfind(&dup,&root,compare)!=p)_Exit(66);
  if(n<8||(i&31)==0)inspect(root,count);
 }
 inspect(root,count);
 for(int i=0;i<rm;i++){
  int k=seq[(n-1-i)];wanted=k;expect_parent=UINTPTR_MAX;inspect(root,count);
  if(expect_parent==UINTPTR_MAX)_Exit(67);
  void *p=tdelete(keys+k,&root,compare);if(!p||(expect_parent&&(uintptr_t)p!=expect_parent))_Exit(68);
  if(tfind(keys+k,&root,compare)||tdelete(keys+k,&root,compare))_Exit(69);
  used[k]=0;--count;
  if(n<8||(i&31)==0)inspect(root,count);
 }
 inspect(root,count);kind=0;tdestroy(root,release);if(kind!=count)_Exit(70);for(int i=0;i<520;i++)if(used[i])_Exit(71);
}
static void perm(int *p,int at){if(at==6){for(int k=0;k<=6;k++)run(p,6,k);return;}
 for(int i=at;i<6;i++){int a=p[at],b=p[i];p[at]=b;p[i]=a;perm(p,at+1);p[at]=a;p[i]=b;}}
int main(void){
 for(int i=0;i<520;i++)keys[i]=i;
 compare_paths();
 if(tsearch(keys,0,compare)||tfind(keys,0,compare)||tdelete(keys,0,compare))return 72;
 tdestroy(0,0);int order[513];for(int i=0;i<513;i++)order[i]=i;
 perm(order,0);run(order,513,511);for(int i=0;i<513;i++)order[i]=512-i;run(order,513,350);
 uint32_t state=792137;for(int r=0;r<8;r++){for(int i=512;i>0;i--){state=state*1664525u+1013904223u;int j=(int)(state%(unsigned)(i+1));int k=order[i];order[i]=order[j];order[j]=k;}run(order,513,4+r*64);}
#ifndef VELC_AVL_NO_FAULT
 void *root=0;void *first=tsearch(keys,&root,compare);if(!first)return 73;
 fault=1;if(tsearch(keys,&root,compare)!=first||!fault)return 74;
 errno=0;if(tsearch(keys+1,&root,compare)||fault||errno!=ENOMEM||tfind(keys,&root,compare)!=first||tfind(keys+1,&root,compare))return 75;
 if(!tsearch(keys+1,&root,compare))return 76;
 tdestroy(root,0);
#endif
 printf("AVL cases 5050, observations %llu, visits %llu, digest %016llx\n",(unsigned long long)observations,(unsigned long long)walks,(unsigned long long)digest);return 0;
}
