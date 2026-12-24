#define _GNU_SOURCE
#include <stdio.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <string.h>
static int empty(int fd){char b; errno=0;return read(fd,&b,1)==-1 && errno==EAGAIN;}
static int take(int fd,const char *p,int n){char b[16];return read(fd,b,sizeof b)==n&&!memcmp(b,p,(size_t)n);}
int main(void){
 int p[2]; char b[1024];
 if(pipe2(p,O_NONBLOCK))return 1;
 FILE *s=fdopen(p[1],"w");
 if(!s||setvbuf(s,b,_IOFBF,sizeof b))return 2;
 if(fputs("held",s)<0||!empty(p[0])||fflush(NULL)||!take(p[0],"held",4))return 3;
 if(fputs("done",s)<0||!empty(p[0])||fclose(s)||!take(p[0],"done",4))return 4;
 if(close(p[0])||pipe2(p,O_NONBLOCK))return 5;
 s=fdopen(p[1],"w");
 if(!s||setvbuf(s,b,_IOLBF,sizeof b))return 6;
 if(fputs("abc",s)<0||!empty(p[0])||fputs("x\ny",s)<0||!take(p[0],"abcx\n",5))return 7;
 if(!empty(p[0])||fflush(s)||!take(p[0],"y",1)||fclose(s)||close(p[0]))return 8;
 if(pipe2(p,O_NONBLOCK))return 9;
 s=fdopen(p[1],"w");
 if(!s)return 10;
 setbuf(s,NULL);
 if(fputc('z',s)!='z'||!take(p[0],"z",1)||fclose(s)||close(p[0]))return 11;
 if(setvbuf(stdout,NULL,_IOFBF,1024)||fputs("exit-flushed\n",stdout)<0)return 12;
 return 0;
}
