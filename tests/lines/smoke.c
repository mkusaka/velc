#define _GNU_SOURCE
#include <stdio.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "../observe.h"
static int fail_alloc;
void *__real_realloc(void *,size_t);
void *__wrap_realloc(void *p,size_t n){
 if(fail_alloc){errno=ENOMEM;return NULL;}
 return __real_realloc(p,n);
}
int main(int argc,char **argv){
 if(argc!=2&&argc!=3)return 1;
 FILE *p=fopen(argv[1],"w");
 if(!p)return 2;
 for(int i=0;i<300;i++)if(fputc('a',p)!='a')return 3;
 const char end[]={':','a',0,'b','\n','z'};
 if(fwrite(end,1,sizeof end,p)!=sizeof end||fclose(p))return 4;
 p=fopen(argv[1],"r");if(!p)return 5;
 char *s=NULL;size_t n=99;
 if(argc==3){
    fail_alloc=1;
    SEE(getline(&s,&n,p));SEE(s==NULL);SEE(n);SEE(!!ferror(p));SEE(ftell(p));
    fail_alloc=0;clearerr(p);
    if(fseek(p,0,SEEK_SET))return 20;
 }
 if(getdelim(&s,&n,':',p)!=301||n<302||s[300]!=':'||s[301])return 6;
 if(getline(&s,&n,p)!=4||memcmp(s,"a\0b\n\0",5))return 7;
 if(getline(&s,&n,p)!=1||strcmp(s,"z")||!feof(p))return 8;
 if(ungetc('Q',p)!='Q'||feof(p)||ftell(p)!=305||fgetc(p)!='Q'||fgetc(p)!=EOF||!feof(p))return 9;
 if(ungetc(EOF,p)!=EOF||!feof(p))return 10;
 rewind(p);
 if(fgetc(p)!='a'||fgetc(p)!='a'||ungetc('x',p)!='x'||ungetc(255,p)!=255||ftello(p)!=0)return 11;
 unsigned char r[3];
 if(fread(r,1,3,p)!=3||r[0]!=255||r[1]!='x'||r[2]!='a')return 12;
 if(ungetc('Y',p)!='Y'||fseeko(p,1,SEEK_CUR)||ftello(p)!=3||fgetc(p)!='a')return 13;
 errno=0;
 if(getdelim(NULL,&n,':',p)!=-1||errno!=EINVAL||!ferror(p))return 14;
 clearerr(p);if(ferror(p)||feof(p))return 15;
 free(s);if(fclose(p)||unlink(argv[1]))return 16;
 return 0;
}
