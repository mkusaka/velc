#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>
#include <errno.h>
#include <locale.h>
int main(void){
 if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
 wchar_t *p=0; size_t z=444; FILE *f=open_wmemstream(&p,&z);
 if(!f||!p)return 2;
 printf("init %d %zu %d\n",fwide(f,0)>0,z,*p);
 errno=0; int fd=fileno(f);printf("fd %d %d\n",fd,errno);
 if(fputwc(L'\u00e9',f)==WEOF||fwprintf(f,L"%ls %d",L"\U0001f601",17)<0)return 3;
 printf("length/tell %zu %ld\n",z,ftell(f));
 if(fseek(f,8,SEEK_SET)||fputwc(L'x',f)==WEOF||fflush(f))return 4;
 printf("hole %zu %x %x %x %x\n",z,p[0],p[7],p[8],p[9]);
 if(fseek(f,-2,SEEK_END)||fputwc(L'z',f)==WEOF||fclose(f))return 5;
 printf("overwrite %zu %x %x %x\n",z,p[7],p[8],p[9]);
 free(p);
 f=open_wmemstream(&p,&z); if(!f||fputwc(0,f)==WEOF||fflush(f))return 6;
 printf("nul %zu %ld %x\n",z,ftell(f),p[0]);
 if(fclose(f))return 7;
 free(p); return 0;
}
