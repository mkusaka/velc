#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
int main(int argc,char **argv){
 if(argc!=2)return 1;
 int fd=open(argv[1],O_CREAT|O_EXCL|O_RDWR,0600);if(fd<0)return 2;
 for(int i=0;i<2600;i++)if(write(fd,"x",1)!=1)return 3;
 if(lseek(fd,0,SEEK_SET))return 4;
 FILE *s=fdopen(fd,"r+");
 char staging[1024], b[10];
 if(!s||setvbuf(s,staging,_IOFBF,sizeof staging)||fgetc(s)!='x')return 5;
 if(lseek(fd,0,SEEK_CUR)!=1016||ftell(s)!=1)return 6;
 if(ungetc('q',s)!='q'||ftell(s)!=0||fread(b,1,6,s)!=6||memcmp(b,"qxxxxx",6))return 7;
 if(ftell(s)!=6||fflush(s)||lseek(fd,0,SEEK_CUR)!=6)return 8;
 if(fgetc(s)!='x'||fseeko(s,-2,SEEK_CUR)||ftell(s)!=5)return 9;
 if(fwrite("Q",1,1,s)!=1||fflush(s)||ftell(s)!=6)return 10;
 if(fseek(s,5,SEEK_SET)||fgetc(s)!='Q'||fclose(s)||unlink(argv[1]))return 11;
 int p[2];if(pipe2(p,O_NONBLOCK))return 12;
 s=fdopen(p[0],"r");
 if(!s||setvbuf(s,staging,_IOLBF,sizeof staging))return 13;
 if(fgetc(s)!=EOF||!ferror(s)||feof(s)||errno!=EAGAIN)return 14;
 clearerr(s);
 if(write(p[1],"ab",2)!=2||fgetc(s)!='a'||fgetc(s)!='b'||fgetc(s)!=EOF||!ferror(s)||feof(s)||errno!=EAGAIN)return 15;
 clearerr(s);
 if(write(p[1],"cd",2)!=2||fgetc(s)!='c'||fclose(s)||close(p[1]))return 16;
 return 0;
}
