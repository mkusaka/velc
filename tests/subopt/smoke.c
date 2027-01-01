#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static uint64_t hash=UINT64_C(0xcbf29ce484222325);
static void add(unsigned x){hash=(hash^x)*UINT64_C(0x100000001b3);}
static int fixture(const char *original,char *const *keys){
 char s[9];memset(s,'@',sizeof s);size_t n=strlen(original);if(n>=sizeof s)return 1;memcpy(s,original,n+1);
 char *p=s;
 unsigned limit=(unsigned)strlen(original)+2;
 for(unsigned rep=0;rep<limit;rep++){
  char *start=p,*sep=strchr(start,',');
  size_t len=sep?(size_t)(sep-start):strlen(start);
  char *end=start+len;
  int expected=-1;char *expected_value=0;
  for(int i=0;keys[i];i++){
   size_t size=strlen(keys[i]);
   if(size<=len && !memcmp(start,keys[i],size) && (size==len || start[size]=='=')){
    expected=i;
    if(size<len)expected_value=start+size+1;
    break;
   }
  }
  char *actual=(char*)1;
  errno=ENXIO;int r=getsubopt(&p,keys,&actual);
  if(r!=expected || actual!=expected_value || p!=end+(sep!=0) || *end!=0 || errno!=ENXIO)return 1;
  add((unsigned)(r+1));add((unsigned)(p-s));add(actual?(unsigned)(actual-s)+1:0);
  for(unsigned j=0;j<sizeof s;j++)add((unsigned char)s[j]);
  if(!sep)break;
 }
 return 0;
}
int main(void){
 char *k0[]={"a","b","a=b","x","","a",0},*k1[]={"a=b","a","=b","",0},*k2[]={0};
 char *const *ks[]={k0,k1,k2};
 const char a[]="ab,=x";
 for(unsigned count=0,cap=1;count<=5;count++,cap*=5){
  for(unsigned i=0;i<cap;i++){
   char s[6];unsigned k=i;
   for(unsigned j=0;j<count;j++){s[j]=a[k%5];k/=5;}s[count]=0;
   for(unsigned j=0;j<3;j++)if(fixture(s,ks[j]))return 2;
  }
 }
 char shared[]="x,rest",*p=shared,*value=(char*)1,*keys[]={shared,0};
 if(getsubopt(&p,keys,&value)!=0 || value || p!=shared+2 || shared[1] || strcmp(p,"rest"))return 3;
 printf("getsubopt 11718 generated combinations and a shared key %016lx\n",(unsigned long)hash);
 return 85;
}
