#define _GNU_SOURCE
#include <stdio.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <string.h>
int main(int argc,char **argv){
 if(argc==2){
    int fd[2];char scratch[4096]={0},buf[1024];
    if(pipe2(fd,O_NONBLOCK))return 21;
    while(write(fd[1],scratch,sizeof scratch)>0){}
    if(errno!=EAGAIN)return 22;
    FILE *p=fdopen(fd[1],"w");
    if(!p||setvbuf(p,buf,_IOFBF,sizeof buf)||fputs("pending",p)<0)return 23;
    if(fseek(p,0,SEEK_SET)!=-1||errno!=EAGAIN||!ferror(p))return 24;
    if(fclose(p)!=-1||errno!=EAGAIN||close(fd[0]))return 25;
    return 0;
 }
 if(argc!=3)return 1;
 char b[1024], out[8];
 FILE *p=fopen(argv[1],"w");
 if(!p||setvbuf(p,b,_IOFBF,sizeof b)||fputs("abcd",p)<0||ftell(p)!=4||ftello(p)!=4)return 2;
 if(fseeko(p,-2,SEEK_CUR)||ftell(p)!=2||fputc('Z',p)!='Z'||ftello(p)!=3)return 3;
 int fd=fileno(p);
 if(freopen(argv[1],"r",p)!=p||fileno(p)!=fd||fread(out,1,8,p)!=4||memcmp(out,"abZd",4)||!feof(p))return 4;
 if(fseek(p,-1,SEEK_END)||feof(p)||fgetc(p)!='d')return 5;
 if(fgetc(p)!=EOF||!feof(p))return 6;
 rewind(p);
 if(feof(p)||ferror(p)||ftell(p)!=0||fgetc(p)!='a')return 7;
 if(freopen(argv[2],"we",p)!=p||fileno(p)!=fd||fputs("other",p)<0||fclose(p))return 8;
 p=fopen(argv[1],"a");
 if(!p||setvbuf(p,b,_IOFBF,sizeof b)||fseek(p,0,SEEK_SET)||fputc('x',p)!='x'||ftello(p)!=5||fclose(p))return 9;
 p=fopen(argv[1],"r");
 if(!p)return 10;
 fd=fileno(p);
 errno=0;
 if(freopen("", "r",p)||errno!=ENOENT ||close(fd)!=-1||errno!=EBADF)return 11;
 int pipefd[2];
 if(pipe(pipefd))return 12;
 p=fdopen(pipefd[0],"r");
 if(!p||ftell(p)!=-1||errno!=ESPIPE||fseek(p,0,SEEK_SET)!=-1||errno!=ESPIPE||fclose(p)||close(pipefd[1]))return 13;
 return unlink(argv[1])||unlink(argv[2])?14:0;
}
