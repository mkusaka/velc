#define _GNU_SOURCE
#include <errno.h>
#include <locale.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>
#include <time.h>
#include <wchar.h>
static const wchar_t *fmt[]={
 L"",L"ASCII \u3042\u1e9e\U0001f431", L"%Y-%m-%d %H:%M:%S",L"%+12Y %8F %3C %9G",
 L"%+Y|%07Y|%+3C|%6G",L"%A %a %B %b %h %c %x %D",L"%r %R %T %X %p %n %t %%",
 L"%g %G %u %U %V %w %W %j",L"%Z %z %s",L"%Od|%Ec|%-d|%_d|%0e",
 L"prefix %K then", L"prefix %",L"% 4Y",L"%184467440737095516160Y",L"%_Y|%-F",L"%Z",
 L"%12EY|%+0F|%04G",L"%0Y|%0C|%+F"
};
int main(void){
 size_t page=(size_t)sysconf(_SC_PAGESIZE);
 wchar_t *m=mmap(0,3*page,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(m==MAP_FAILED||mprotect((char*)m+page,page,PROT_READ|PROT_WRITE))return 1;
 wchar_t *end=(wchar_t*)((char*)m+2*page);
 const char *const locales[]={"C","C.UTF-8"};
 const time_t epoch[]={-2208988800ll,-1,0,1,951782400,1577836800,1609459200,2147483647ll,253402300799ll};
 if(setenv("TZ","XST5XDT,M3.2.0,M11.1.0",1))return 7;
 for(int loc=0;loc<2;loc++){
   if(!setlocale(LC_ALL,locales[loc]))return 2;
   locale_t locale=newlocale(LC_ALL_MASK,locales[1-loc],0);
   if(!locale)return 3;
   for(unsigned k=0;k<15;k++){
     struct tm t;
     if(!(k==2||k==3 ? localtime_r(&epoch[k%9],&t) : gmtime_r(&epoch[k%9],&t)))return 4;
     if(k>=9){static const int years[]={-1901,-1900,-1899,8099,8100,10333};t.tm_year=years[k-9];}
     if(k&1){t.tm_gmtoff=-19800;t.tm_zone="ABCDEFGHIJKLMNOP";}
     if(k%3==1)t.tm_zone="\xc3\xa9";
     if(k==4)t.tm_isdst=-1;
     for(unsigned f=0;f<sizeof fmt/sizeof *fmt;f++)for(int cap=0;cap<=42;cap++){
       wchar_t *p=end-cap;
       p[-1]=667;for(int i=0;i<cap;i++)p[i]=97;
       errno=71;
       size_t r=(cap&1)?wcsftime_l(p,cap,fmt[f],&t,locale):wcsftime(p,cap,fmt[f],&t);
       int e=errno;
       if(p[-1]!=667 || (r&&(r>=(size_t)cap||p[r]!=0)))return 5;
       if(fwrite(&r,sizeof r,1,stdout)!=1||fwrite(&e,sizeof e,1,stdout)!=1||fwrite(p,sizeof *p,cap,stdout)!=(size_t)cap)return 6;
     }
   }
   freelocale(locale);
 }
 return munmap(m,3*page)!=0;
}
