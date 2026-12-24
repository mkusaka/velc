#define _GNU_SOURCE 1
#include <stdio.h>
#include <unistd.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>

static int verify(FILE *f,const char *name,const unsigned char *want,size_t n) {
    size_t length=7676;
    const char *got=fgetln(f,&length);
    if(!got||length!=n||memcmp(got,want,n))return -1;
    unsigned hash=2166136261u;
    for(size_t i=0;i<n;i++)hash=(hash^(unsigned char)got[i])*16777619u;
    printf("%s %zu %08x %d %d\n",name,length,hash,feof(f),ferror(f));
    return 0;
}
int main(void) {
    enum { LONG=73729 };
    static unsigned char long_line[LONG];
    for(size_t i=0;i<LONG-1;i++)long_line[i]=(unsigned char)('A'+i%22);
    long_line[LONG-1]='\n';
    FILE *f=tmpfile();
    if(!f || fwrite("a\0b\n\n",1,5,f)!=5 || fwrite(long_line,1,LONG,f)!=LONG ||
       fputs("tail",f)<0 || fseek(f,0,SEEK_SET)) return 1;
    if(verify(f,"embedded",(const unsigned char *)"a\0b\n",4)||ftell(f)!=4)return 2;
    if(verify(f,"newline",(const unsigned char *)"\n",1)||ftell(f)!=5)return 3;
    if(verify(f,"long",long_line,LONG)||ftell(f)!=5+LONG)return 4;
    if(verify(f,"unterminated",(const unsigned char *)"tail",4)||!feof(f))return 5;
    size_t len=888;
    if(fgetln(f,&len)||len!=888||!feof(f)||ferror(f)||fclose(f))return 6;
    puts("sticky eof leaves length unchanged");
    int pipes[2];
    if(pipe(pipes)||write(pipes[1],"p\nq\nlast",8)!=8||close(pipes[1]))return 7;
    f=fdopen(pipes[0],"r"); if(!f)return 8;
    if(fgetc(f)!='p'||ungetc('X',f)!='X'||verify(f,"pipe-pushback",(const unsigned char *)"X\n",2)||
       verify(f,"pipe-next",(const unsigned char *)"q\n",2)||
       verify(f,"pipe-tail",(const unsigned char *)"last",4)||fclose(f))return 9;
    char data[]="01\n2";
    f=fmemopen(data,sizeof(data)-1,"r");
    if(!f||setvbuf(f,NULL,_IONBF,0)||verify(f,"unbuffered",(const unsigned char *)"01\n",3)||
       verify(f,"unbuffered-tail",(const unsigned char *)"2",1)||fclose(f))return 10;
    f=tmpfile(); if(!f)return 11;
    if(close(fileno(f)))return 12;
    errno=0;len=991;
    if(fgetln(f,&len)||len!=991||!ferror(f)||feof(f)||errno!=EBADF)return 13;
    printf("read failure leaves length unchanged %d\n",errno);
    if(fclose(f)!=EOF)return 14;
    return 0;
}
