#define _GNU_SOURCE 1
#include <stdio.h>
#include <locale.h>
#include <wchar.h>
#include <stdlib.h>
#include <errno.h>
#include <string.h>
int main(void){
 if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
 wchar_t *a=NULL,*b=NULL,*c=NULL,mark=44;int n=-1;
 if(sscanf("\xc3\xa9! ab123","%2mlc%*1mlc %2ml[a-z]%mls%n",&a,&b,&c,&n)!=3||
    a[0]!=0xe9||wcscmp(b,L"ab")||wcscmp(c,L"123")||n!=9)return 2;
 printf("%x %ls %ls %d\n",(unsigned)a[0],b,c,n);free(a);free(b);free(c);
 a=&mark;
 if(sscanf("z","%2mlc",&a)!=0||a!=&mark||mark!=44)return 3;
 errno=0;
 if(sscanf("\xc3""!", "%mls",&a)!=EOF||a!=&mark||errno!=EILSEQ)return 4;
 char input[131];memset(input,'a',126);memcpy(input+126,"-end",5);
 FILE *f=fmemopen(input,130,"r");if(!f)return 5;
 if(fscanf(f,"%ml[a-z]",&a)!=1||wcslen(a)!=126||a[125]!=L'a'||a[126]||
    ftell(f)!=126||fgetc(f)!='-')return 6;
 free(a);a=NULL;
 if(fscanf(f,"%mls",&a)!=1||wcscmp(a,L"end")||fclose(f))return 7;
 free(a);
 char utf[]="\xc3\xa9";
 f=fmemopen(utf,2,"r");a=&mark;
 if(!f||fscanf(f,"%3mlc",&a)!=0||a!=&mark||!feof(f)||ftell(f)!=2||fclose(f))return 8;
 puts("wide dynamic growth, byte-width and rollback verified");return 0;
}
