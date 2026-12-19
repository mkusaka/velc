#define _GNU_SOURCE
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
static long long saved(const fpos_t *p){long long v;memcpy(&v,p,8);return v;}
static int filled(const fpos_t *p, unsigned start,unsigned char b){
 const unsigned char *q=(const unsigned char *)p;
 for(unsigned k=start;k<sizeof(*p);k++)if(q[k]!=b)return 0;
 return 1;
}
int main(int argc,char **argv){
 if(argc!=2)return 1;
 FILE *s=fopen(argv[1],"w+");char b[1024];
 fpos_t a,z;
 _Static_assert(sizeof(fpos_t)==16,"pinned x86_64 musl ABI");
 if(!s||setvbuf(s,b,_IOFBF,sizeof b)||fputs("abcd",s)<0)return 2;
 memset(&a,0x5a,sizeof a);
 if(fgetpos(s,&a)||saved(&a)!=4||!filled(&a,8,0x5a))return 3;
 rewind(s);
 if(fgetc(s)!='a'||fgetc(s)!='b'||ungetc('z',s)!='z')return 4;
 memset(&z,0x23,sizeof z);
 if(fgetpos(s,&z)||saved(&z)!=1||!filled(&z,8,0x23)||fgetc(s)!='z')return 5;
 if(fsetpos(s,&a)||fgetc(s)!=EOF||!feof(s)||fsetpos(s,&z)||feof(s)||fgetc(s)!='b')return 6;
 if(freopen(argv[1],"r",s)!=s||fsetpos(s,&z)||fgetc(s)!='b'||fclose(s)||unlink(argv[1]))return 7;
 int p[2];if(pipe(p))return 8;
 s=fdopen(p[0],"r");if(!s)return 9;
 memset(&a,0xaa,sizeof a);
 if(fgetpos(s,&a)!=-1||errno!=ESPIPE||!filled(&a,0,0xaa)||fsetpos(s,&z)!=-1||errno!=ESPIPE)return 10;
 if(fclose(s)||close(p[1]))return 11;
 return 0;
}
