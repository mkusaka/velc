#define _GNU_SOURCE
#include <errno.h>
#include <iconv.h>
#include <locale.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
static const char *const names[]={"","utf8","char","wchart","ucs2be","ucs2le","ucs2","utf16be","utf16le","utf16","utf32be",
 "ucs4be","utf32le","ucs4le","utf32","ucs4","ascii","usascii","iso646","iso646us","iso88591","latin1","iso88592","iso88594",
 "iso88595","iso88599","iso885910","iso885913","iso885914","iso885915","iso885916"};
static int trial(const char *name){
    char orig[]="A", data[16]={0}, final[8]={0},*p=orig,*q=data;
    size_t z=1,n=sizeof data;
    errno=74;
    iconv_t a=iconv_open(name,"UTF-8"),b=iconv_open("UTF-8",name);
    const int fail=a==(iconv_t)-1||b==(iconv_t)-1;
    const int saved=errno;
    if(a!=(iconv_t)-1&&b!=(iconv_t)-1){
        if(iconv(a,&p,&z,&q,&n)==(size_t)-1||z!=0)return 1;
        p=data;q=final;z=sizeof data-n;
        size_t left=sizeof final;
        if(iconv(b,&p,&z,&q,&left)==(size_t)-1||z!=0||strcmp(final,"A"))return 2;
    }
    if(a!=(iconv_t)-1&&iconv_close(a))return 3;
    if(b!=(iconv_t)-1&&iconv_close(b))return 4;
    if(putchar(fail)==EOF||putchar(saved)==EOF||
       fwrite(data,sizeof data,1,stdout)!=1||fwrite(final,sizeof final,1,stdout)!=1)return 5;
    return 0;
}
int main(void){
 size_t page=(size_t)sysconf(_SC_PAGESIZE);
 char *m=mmap(0,page*3,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 if(m==MAP_FAILED||mprotect(m+page,page,PROT_READ|PROT_WRITE))return 1;
 for(int loc=0;loc<2;loc++){
    if(!setlocale(LC_ALL,loc?"C.UTF-8":"C"))return 2;
    for(unsigned i=0;i<sizeof names/sizeof *names;i++){
       size_t n=strlen(names[i]);
       char *p=m+2*page-n-1;
       memcpy(p,names[i],n+1);
       if(trial(p))return 3;
       for(size_t k=0;k<n;k++){
           char b=p[k];
           if(b>='a'&&b<='z')p[k]=(char)(b-32);
           if(trial(p))return 4;
           p[k]=b;
       }
       if(n){
          char *q=p-2;q[0]='+';q[1]='_';
          if(trial(q))return 5;
          q=p-1;
          for(size_t k=0;k<n;k++){
              memcpy(q,names[i],n+1);memmove(q+k+1,q+k,n-k+1);q[k]='-';
              if(trial(q))return 6;
          }
          memcpy(q,names[i],n);q[n]='-';q[n+1]=0;
          if(trial(q))return 7;
       }
    }
 }
 return munmap(m,page*3)!=0;
}
