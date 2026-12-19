#define _POSIX_C_SOURCE 200809L
#include <stdio.h>
#include <time.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
static unsigned char b[4096];
static unsigned char value(unsigned i){return (unsigned char)(i*13u+(i>>7));}
static uint64_t now(void){struct timespec t; if(clock_gettime(CLOCK_PROCESS_CPUTIME_ID,&t))exit(71);return t.tv_sec*UINT64_C(1000000000)+t.tv_nsec;}
int main(int ac,char**v){
 if(ac!=4)return 2;
 int m=atoi(v[1]),n=atoi(v[2]);FILE*f=fopen(v[3],m&1?"wb":"rb");if(!f)return 3;
 unsigned long long h=0;uint64_t t=now();
 if(m<2){for(int i=0;i<n;i++){int c=m==1?fputc(value(i),f):fgetc(f);if(c!=value(i))return 5;h+=(unsigned)c;}}
 else {for(int i=0;i<n;i+=4096){if(m==3){for(int j=0;j<4096;j++)b[j]=value(i+j);if(fwrite(b,1,4096,f)!=4096)return 6;}
 else{if(fread(b,1,4096,f)!=4096)return 7;}for(int j=0;j<4096;j++){if(b[j]!=value(i+j))return 8;h+=b[j];}}}
 if(fclose(f)){return 9;}
 t=now()-t;printf("%llu %llu\n",h,(unsigned long long)t);return 0;
}
