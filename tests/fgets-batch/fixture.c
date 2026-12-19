#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#define CHECK(x) do{if(!(x))return __LINE__;}while(0)
static unsigned char raw[13073];
static char result[4105];

int main(void)
{
    unsigned count=0;
    for(size_t i=0;i<sizeof raw;i++)raw[i]=i%37==0?0:(unsigned char)(32+i%95);
    const size_t marks[]={0,31,32,63,64,127,128,1023,1024,1025,4095,4096,8191};
    for(size_t i=0;i<sizeof marks/sizeof *marks;i++)raw[marks[i]]='\n';
    FILE *f=tmpfile();
    CHECK(f&&fwrite(raw,1,sizeof raw,f)==sizeof raw&&!fflush(f));
    const int caps[]={2,3,16,32,33,64,128,129,1023,1024,1025,4097};
    for(size_t k=0;k<sizeof caps/sizeof *caps;k++){
        CHECK(!fseek(f,0,SEEK_SET));
        unsigned char first=raw[0];
        if(k%2){
            CHECK(fgetc(f)==first&&ungetc('X',f)=='X');
            raw[0]='X';
        }
        size_t at=0;
        while(at<sizeof raw){
            int cap=caps[k];
            size_t upper=sizeof raw-at;
            if(upper>(size_t)cap-1)upper=(size_t)cap-1;
            size_t n=0;
            do { ++n; }while(n<upper&&raw[at+n-1]!='\n');
            memset(result,0x5a,sizeof result);
            char *(*read_line)(char *,int,FILE *)=k%2?fgets_unlocked:fgets;
            CHECK(read_line(result,cap,f)==result);
            CHECK(!memcmp(result,raw+at,n)&&result[n]==0);
            for(size_t j=n+1;j<sizeof result&&j<n+8;j++)CHECK(result[j]==0x5a);
            at+=n;
            CHECK(ftell(f)==(long)at&&!ferror(f));
            count++;
        }
        raw[0]=first;
        result[0]='Q';
        CHECK(!fgets(result,caps[k],f)&&feof(f)&&!ferror(f)&&result[0]=='Q');
    }
    CHECK(!fseek(f,0,SEEK_SET));
    result[0]='x'; result[1]='y';
    CHECK(!fgets(result,0,f)&&result[0]=='x'&&ftell(f)==0);
    CHECK(fgets(result,1,f)==result&&!result[0]&&result[1]=='y'&&ftell(f)==0);
    CHECK(!fclose(f));

    int io[2];
    CHECK(!pipe2(io,O_NONBLOCK|O_CLOEXEC));
    f=fdopen(io[0],"r"); CHECK(f);
    CHECK(write(io[1],"x\0y",3)==3);
    memset(result,0x5a,sizeof result); errno=0;
    CHECK(!fgets(result,64,f)&&errno==EAGAIN&&ferror(f)&&!feof(f));
    CHECK(!memcmp(result,"x\0y",3)&&result[3]==0x5a);
    clearerr(f);
    CHECK(write(io[1],"ok\n",3)==3&&fgets(result,64,f)==result&&
          !memcmp(result,"ok\n\0",4)&&!ferror(f)&&!feof(f));
    CHECK(!close(io[1])&&!fgets(result,64,f)&&feof(f)&&!ferror(f)&&!fclose(f));
    printf("fgets bounded cached lines, partial error, cap and EOF: %u\n",count);
    return 0;
}
