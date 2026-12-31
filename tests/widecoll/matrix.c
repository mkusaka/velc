#define _GNU_SOURCE
#include <errno.h>
#include <limits.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <unistd.h>
#include <wchar.h>
#include <wctype.h>
_Static_assert(sizeof(wchar_t)==4&&sizeof(wint_t)==4,"Linux x86-64 wide ABI");
static uint32_t seed=0x2a7d253bU;
static uint32_t rnd(void) {seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;return seed;}
static int oom(void) {
 enum {WORDS=1048576};
 wchar_t *s=mmap(0,(WORDS+1)*sizeof *s,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(s==MAP_FAILED)return 13;
 for(size_t i=0;i<WORDS;i++)s[i]=L'x';
 s[WORDS]=0;
 struct rlimit r;
 if(getrlimit(RLIMIT_AS,&r))return 14;
 r.rlim_cur=0;
 if(setrlimit(RLIMIT_AS,&r))return 15;
 errno=0;wchar_t *x=wcsdup(s);int e=errno;
 if(x!=0){free(x);return 16;}
 return e!=ENOMEM||s[WORDS]!=0;
}
static const wchar_t *special[]={
 L"",L"A",L"a",L"Az",L"aZ",L"et",L"\x00e9",L"\x00c9",L"\x0301",
 L"\x0130",L"i",L"I",L"\x0131",L"\x0141",L"\x0142",
 L"\x0391",L"\x03b1",L"\x03a3",L"\x03c3",L"\x03c2",L"\x0410",L"\x0430",
 L"\x10400",L"\x10428",L"\x1f600",L"\xff21",L"\xff41",L"\x212a",L"k",L"K",L"\x1e9e",L"\xdf",
};
static const uint32_t edges[]={0x41,0x61,0x7f,0x80,0x100,0xd7ff,0xd800,0xdfff,0xe000,0xffff,
    0x10400,0x10428,0x10ffff,0x110000,0x7fffffff,0x80000000U,0xffffff80U,0xffffffffU};
static int matrix(void) {
 enum {P=4096};
 char *mem=mmap(0,6*P,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(mem==MAP_FAILED||mprotect(mem+P,P,PROT_NONE)||mprotect(mem+3*P,P,PROT_NONE)||mprotect(mem+5*P,P,PROT_NONE))return 2;
 wchar_t *xend=(wchar_t *)(mem+P), *yend=(wchar_t *)(mem+3*P), *destend=(wchar_t *)(mem+5*P);
 locale_t c=newlocale(LC_ALL_MASK,"C",0),u=newlocale(LC_ALL_MASK,"C.UTF-8",0);
 if(!c||!u)return 3;
 for(unsigned loc=0;loc<3;loc++){
   if(!setlocale(LC_ALL,(const char *[]){"C","C.UTF-8","POSIX"}[loc]))return 4;
   for(unsigned id=0;id<1800;id++){
     wchar_t a[22],b[22];size_t la=0,lb=0;
     if(id<72){la=wcslen(special[id%32]);lb=wcslen(special[(id*13/11)%32]);memcpy(a,special[id%32],(la+1)*4);memcpy(b,special[(id*13/11)%32],(lb+1)*4);}
     else{
      la=rnd()%20;lb=rnd()%20;
      for(size_t k=0;k<la;k++)a[k]=(wchar_t)(id%3==0?edges[rnd()%(sizeof edges/sizeof *edges)]:(rnd()%0x10ffff)+1);
      for(size_t k=0;k<lb;k++)b[k]=(wchar_t)(id%3==0?edges[rnd()%(sizeof edges/sizeof *edges)]:(rnd()%0x10ffff)+1);
      if(id%5==0)for(size_t k=0;k<la&&k<lb&&k<8;k++)b[k]=a[k];
      a[la]=0;b[lb]=0;
     }
     wchar_t *x=xend-la-1,*y=yend-lb-1;
     memcpy(x,a,(la+1)*4);memcpy(y,b,(lb+1)*4);
     locale_t explicit=id%2?c:u;
     for(unsigned q=0;q<7;q++){
      size_t cap=(size_t[]){0,1,2,la,la+1,la+2,22}[q];
      size_t n=(size_t[]){0,1,3,la,lb,10,(size_t)-1}[q];
      wchar_t *d=destend-cap;
      d[-1]=(wchar_t)0x7b857b85;
      for(size_t k=0;k<cap;k++)d[k]=(wchar_t)0x12541254;
      errno=81;
      size_t l=q%2?wcsxfrm_l(cap?d:NULL,x,cap,explicit):wcsxfrm(cap?d:NULL,x,cap);
      int wx_errno=errno;
      int col=wcscoll(x,y),e_col=wcscoll_l(x,y,explicit),cmp=wcscasecmp(x,y),e_cmp=wcscasecmp_l(x,y,explicit);
      int bounded=wcsncasecmp(x,y,n),e_bounded=wcsncasecmp_l(x,y,n,explicit);
      printf("%u %u %u %zu %d %d %d %d %d %d %d %d ",loc,id,q,l,wx_errno,col,e_col,cmp,e_cmp,bounded,e_bounded,d[-1]);
      for(size_t k=0;k<cap;k++)printf("%08x",(uint32_t)d[k]);
      puts("");
      if(l!=la||memcmp(x,a,(la+1)*4)||memcmp(y,b,(lb+1)*4))return 5;
     }
     errno=81;
     wchar_t *fresh=wcsdup(x);
     if(!fresh||fresh==x||errno!=81||memcmp(fresh,x,(la+1)*4))return 6;
     if(la){fresh[0]^=1;if(memcmp(x,a,(la+1)*4))return 7;}
     free(fresh);
   }
   for(unsigned p=0;p<8;p++){
    size_t cap=(size_t[]){0,1,2,3,4,5,6,7}[p];
    char *d=(char*)destend-cap;if(cap)memset(d,0xa5,cap);d[-1]=0x7b;
    const char *a="x\303\251",*b="x\303\211";
    errno=81;size_t l=p%2?strxfrm_l(cap?d:0,a,cap,u):strxfrm(cap?d:0,a,cap);
    printf("narrow %u %u %zu %d %d %d %u ",loc,p,l,errno,strcoll(a,b),strcoll_l(a,b,c),(unsigned char)d[-1]);
    for(size_t q=0;q<cap;q++)printf("%02x",(unsigned char)d[q]);
    puts("");
   }
   const size_t bulk=257;
   wchar_t *key=xend-bulk-1,*fit=destend-bulk-1;
   for(size_t k=0;k<bulk;k++)key[k]=(wchar_t)(k+1);
   key[bulk]=0;
   if(wcsxfrm(fit,key,bulk+2)!=bulk||wmemcmp(fit,key,bulk+1))return 9;
   fit[bulk]=L'Z';
   if(wcsxfrm_l(fit,key,bulk+2,u)!=bulk||wmemcmp(fit,key,bulk+1))return 10;
   wchar_t *x=xend-3,*y=yend-3;
   x[0]=L'A';x[1]=(wchar_t)0x10400;x[2]=L'Z';y[0]=L'a';y[1]=(wchar_t)0x10428;y[2]=L'z';
   if(wcsncasecmp(x,y,3)||wcsncasecmp_l(x,y,3,u)||wcsncasecmp(xend,yend,0))return 8;
 }
 freelocale(c);freelocale(u);
 return 0;
}
int main(int argc,char **argv){(void)argv;return argc>1?oom():matrix();}
