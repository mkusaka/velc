#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdlib.h>
#include <wchar.h>
#include <locale.h>
#include <string.h>
#include <errno.h>
#include <unistd.h>
static FILE *in(const char *p,size_t n){FILE *f=tmpfile();if(!f||write(fileno(f),p,n)!=(ssize_t)n||lseek(fileno(f),0,SEEK_SET))return NULL;return f;}
int main(void){
 if(!setlocale(LC_ALL,"C.UTF-8"))return 1;
 char *b=NULL,*c=NULL,*q=NULL;wchar_t *a=NULL,*w=NULL,mark=55;int n=-1;
 if(swscanf(L"\u00e9\u732b word ab123!   WXYZ",L"%2mlc %ms %2m[a-z]%*3ml[0-9]%mlc %4mc%n",&a,&b,&c,&w,&q,&n)!=5||
    a[0]!=0xe9||a[1]!=0x732b||strcmp(b,"word")||strcmp(c,"ab")||w[0]!=L'!'||memcmp(q,"WXYZ",4)||n!=21)return 2;
 printf("%x %x %s %s %lc %.4s %d\n",(unsigned)a[0],(unsigned)a[1],b,c,w[0],q,n);
 free(a);free(b);free(c);free(w);free(q);
 if(swscanf(L"\u00e9\u732b!",L"%2ms",&b)!=1||strcmp(b,"\xc3\xa9\xe7\x8c\xab"))return 3;
 free(b);
 a=&mark;if(swscanf(L"x",L"%3mlc",&a)!=0||a!=&mark||mark!=55)return 4;
 char input[157];memset(input,'z',150);memcpy(input+150,"-abcde",7);
 FILE *f=in(input,156);
 if(!f||fwscanf(f,L"%ml[z]",&a)!=1||wcslen(a)!=150||a[149]!=L'z'||ftell(f)!=150||fgetwc(f)!=L'-')return 5;
 free(a);
 if(fwscanf(f,L"%3ms",&b)!=1||strcmp(b,"abc")||fgetwc(f)!=L'd'||fclose(f))return 6;
 free(b);
 char invalid[]="\xc0";
 f=in(invalid,1);a=&mark;errno=0;
 if(!f||fwscanf(f,L"%mls",&a)!=EOF||a!=&mark||errno!=EILSEQ||ferror(f)||fclose(f))return 7;
 puts("wide formats allocate both destinations; exact cursor and EILSEQ");return 0;
}
