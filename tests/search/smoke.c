#define _GNU_SOURCE
#include <errno.h>
#include <search.h>
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#define C(x,n) do{if(!(x))return n;}while(0)
_Static_assert(sizeof(ENTRY)==16 && _Alignof(ENTRY)==8,"ENTRY LP64");
_Static_assert(sizeof(struct hsearch_data)==16 && _Alignof(struct hsearch_data)==8,"hsearch_data LP64");
static int inject,failed;
void *__real_calloc(size_t n,size_t w);
void *__wrap_calloc(size_t n,size_t w){
 if(inject && n>=16 && w==sizeof(ENTRY)){errno=ENOMEM;failed++;return 0;}
 return __real_calloc(n,w);
}
static int cmp(const void *a,const void *b){return *(const int *)a!=*(const int *)b;}
int main(void){
 static char k[8][7]={"AaAaAa","AaAaBB","AaBBAa","AaBBBB","BBAaAa","BBAaBB","BBBBAa","BBBBBB"};
 struct hsearch_data t={0},other={0};
 ENTRY *r=0;
 C(hcreate_r(1,&t)==1 && hcreate_r(1,&other)==1,101);
 inject=1; /* Six of eight slots are used before the table grows. */
 for(int i=0;i<6;i++){
  C(hsearch_r((ENTRY){k[i],(void *)(uintptr_t)(i+10)},ENTER,&r,&t) && r && r->key==k[i],102);
 }
 C(!failed,123);
 errno=0;
 C(!hsearch_r((ENTRY){k[6],(void *)1},ENTER,&r,&t) && !r && errno==ENOMEM && failed==1,103);
 inject=0;
 C(!hsearch_r((ENTRY){k[6],0},FIND,&r,&t) && !r,104);
 for(int i=0;i<6;i++) {
  C(hsearch_r((ENTRY){k[i],0},FIND,&r,&t) && r->data==(void *)(uintptr_t)(i+10),105);
 }
 C(hsearch_r((ENTRY){k[6],(void *)18},ENTER,&r,&t) && r->data==(void *)18,106);
 C(hsearch_r((ENTRY){k[6],(void *)99},ENTER,&r,&t) && r->data==(void *)18,107);
 C(!hsearch_r((ENTRY){k[0],0},FIND,&r,&other),108);
 hdestroy_r(&t);hdestroy_r(&other);
 C(!t.__tab && !other.__tab,124);hdestroy_r(&t);
 errno=0;C(!hcreate_r((size_t)-1,&t) && errno==ENOMEM,109);hdestroy_r(&t);
 C(hcreate(1) && hsearch((ENTRY){k[0],(void *)7},ENTER)->data==(void *)7,110);
 C(hsearch((ENTRY){k[0],0},FIND)->data==(void *)7 && !hsearch((ENTRY){k[7],0},FIND),111);
 hdestroy();
 struct rlimit little={32<<20,32<<20};
 C(!setrlimit(RLIMIT_AS,&little),118);
 for(int i=0;i<2000;i++){C(hcreate_r(4000,&t),119);hdestroy_r(&t);} /* More than there is, if one stays. */
 static char many[3000][5];
 for(int i=0;i<3000;i++)for(int k=0,n=i;k<4;k++,n/=10)many[i][k]='0'+n%10;
 for(int j=0;j<2500;j++){ /* The same for the tables that it grows out of. */
  C(hcreate_r(1,&t),120);
  for(int i=0;i<3000;i++)C(hsearch_r((ENTRY){many[i],many[i]},ENTER,&r,&t),121);
  C(hsearch_r((ENTRY){many[2999],0},FIND,&r,&t) && r->data==many[2999],122);
  hdestroy_r(&t);
 }
 int arr[6]={2,1,3},n2=3,n4=4;size_t n=3;
 C(lsearch(&n2,arr,&n,sizeof(int),cmp)==arr+2 && n==3,112);
 C(!lfind(&n4,arr,&n,sizeof(int),cmp) && n==3,113);
 C(lsearch(&n4,arr,&n,sizeof(int),cmp)==arr+3 && arr[3]==4 && n==4,114);
 struct qelem a,b,c;
 insque(&a,0);insque(&b,&a);insque(&c,&a);
 C(a.q_forw==&c && c.q_back==&a && c.q_forw==&b && b.q_back==&c,115);
 remque(&c);C(a.q_forw==&b && b.q_back==&a,116);
 remque(&a);C(!b.q_back && !b.q_forw,117);
 return 57;
}
