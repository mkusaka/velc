#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <errno.h>
#include <string.h>
#include <stdint.h>
#include <stdlib.h>
int main(void){
 const char alphabet[]="0x+ -789Af!";
 char input[5]={0};
 const char *f[]={"%i%n","%2i%n","%3x%n","%2o%n","%3u%n","%d%n"};
 for(size_t i=0;i<sizeof(alphabet)-1;i++)for(size_t j=0;j<sizeof(alphabet)-1;j++)for(size_t k=0;k<sizeof(alphabet)-1;k++){
  input[0]=alphabet[i];input[1]=alphabet[j];input[2]=alphabet[k];
  for(size_t l=0;l<sizeof(f)/sizeof(*f);l++){
   FILE *s=fmemopen(input,3,"r"); if(!s)return 1;
   int n=-1,si=111;unsigned ui=111;
   errno=0;
   int result=(l==0||l==1||l==5)?fscanf(s,f[l],&si,&n):fscanf(s,f[l],&ui,&n);
   int e=errno,o=feof(s);long pos=ftell(s);int byte=fgetc(s);
   printf("%zu %zu %zu %zu %d %d %d %u %d %d %ld %d\n",i,j,k,l,result,n,si,ui,e,o,pos,byte);
   if(fclose(s)!=0)return 2;
  }
 }
}
