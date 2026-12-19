#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(void) {
    char *a=NULL,*b=NULL,*c=NULL;int n=-1;
    if(sscanf("    short  abc123!?","%ms %3m[a-z]%*3m[0-9]%2mc%n",&a,&b,&c,&n)!=3||
       strcmp(a,"short")||strcmp(b,"abc")||memcmp(c,"!?",2)||n!=19)return 1;
    printf("%s %s %c%c %d\n",a,b,c[0],c[1],n); free(a);free(b);free(c);
    char marker=0; a=&marker;
    int r=sscanf("x","%2mc",&a);
    if(r!=0||a!=&marker)return 2;
    r=sscanf("x","%m[0-9]",&a);
    if(r!=0||a!=&marker)return 3;
    char text[140];
    memset(text,'g',128);memcpy(text+128,"-abc",5);
    FILE *f=fmemopen(text,132,"r");
    if(!f)return 4;
    a=NULL;
    if(fscanf(f,"%m[g]",&a)!=1||strlen(a)!=128||memcmp(a,text,128)||ftell(f)!=128||fgetc(f)!='-')return 5;
    free(a);
    b=NULL;
    if(fscanf(f,"%2ms",&b)!=1||strcmp(b,"ab")||fgetc(f)!='c'||fclose(f))return 6;
    free(b); puts("128-byte allocation and exact cursor");return 0;
}
