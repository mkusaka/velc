#define _GNU_SOURCE 1
#include <stdio.h>
int main(void){
 char sentinel=42,*p=&sentinel;
 if(sscanf("x","%2mc",&p)!=0||p!=&sentinel||sentinel!=42)return 1;
 char one='x';FILE *f=fmemopen(&one,1,"r");
 if(!f)return 2;
 p=&sentinel;
 if(fscanf(f,"%2mc",&p)!=0||p!=&sentinel||sentinel!=42||!feof(f)||ftell(f)!=1)return 3;
 return fclose(f)!=0;
}
