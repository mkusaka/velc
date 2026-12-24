#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wctype.h>
static const char *dict[]={"alnum","alpha","blank","cntrl","digit","graph","lower","print","punct","space","upper","xdigit","toupper","tolower"};
static const wint_t ch[]={'A','a','9','\n',' ',0,0xe9,0xdf,0x391,0x3c2,0x4e2d,0xff21,0x10400,0x10428,0x1f431,0x10ffff,WEOF};
static int row(const char *name,locale_t l){
 errno=77;
 wctype_t a=wctype(name),b=wctype_l(name,l);
 wctrans_t x=wctrans(name),y=wctrans_l(name,l);
 if(errno!=77||a!=b||x!=y)return 1;
 uint64_t ids[2]={(uint64_t)a,(uint64_t)(uintptr_t)x};
 if(fwrite(ids,sizeof ids,1,stdout)!=1)return 1;
 for(unsigned i=0;i<sizeof ch/sizeof *ch;i++){
   const uint32_t z[2]={a?(unsigned)iswctype_l(ch[i],a,l):0,x?(unsigned)towctrans_l(ch[i],x,l):0};
   if(fwrite(z,sizeof z,1,stdout)!=1)return 1;
 }
 return 0;
}
int main(void) {
 size_t page=(size_t)sysconf(_SC_PAGESIZE);
 char *mem=mmap(0,3*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(mem==MAP_FAILED||mprotect(mem+page,page,PROT_READ|PROT_WRITE))return 1;
 for(int mode=0;mode<2;mode++){
   if(!setlocale(LC_ALL,mode?"C.UTF-8":"C"))return 2;
   locale_t l=newlocale(LC_ALL_MASK,mode?"C":"C.UTF-8",0);if(!l)return 3;
   for(unsigned i=0;i<sizeof dict/sizeof *dict;i++){
     size_t n=strlen(dict[i]);char *p=mem+2*page-n-1;
     memcpy(p,dict[i],n+1);
     if(row(p,l))return 4;
     for(size_t k=0;k<n;k++){
       char save=p[k];
       for(int b=1;b<=255;b++){p[k]=(char)b;if(row(p,l))return 5;}
       p[k]=save;
     }
     for(size_t k=0;k<n;k++){char save=p[k];p[k]=0;if(row(p,l))return 6;p[k]=save;}
     char *q=p-1;*q=' '+(char)i;
     if(row(q,l))return 7;
   }
   freelocale(l);
 }
 return munmap(mem,3*page)!=0;
}
