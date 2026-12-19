#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <wchar.h>
#include <locale.h>
int main(int n,char **v){
 if(n!=2)return 1;
 int mode=v[1][0]-'0';if(!setlocale(LC_CTYPE,"C.UTF-8"))return 2;
 if(mode==1)fwide(stderr,1);
 if(mode==2)fwide(stderr,-1);
 int dir=fwide(stderr,0);if(!setlocale(LC_CTYPE,"C"))return 3;
 if(mode==3){if(close(2))return 4;}
 int values[]={0,1,2,9,12,13,22,34,84,147,-17};const char *p[]={NULL,"","velc fixture","prefix:","\303\251"};
 for(size_t i=0;i<sizeof values/sizeof *values;i++)for(size_t j=0;j<sizeof p/sizeof *p;j++){
 errno=values[i];perror(p[j]);int e=errno,code=ferror(stderr);
 if(fwide(stderr,0)!=dir)return 5;
 printf("%zu %zu %d %d %d\n",i,j,e,!!code,dir);}
 if(mode==1){errno=0;if(fputwc(0x00e9,stderr)!=0x00e9)return 6;}
 return 0;}
