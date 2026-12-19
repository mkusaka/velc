#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdio_ext.h>
#include <fcntl.h>
#include <errno.h>
#include <unistd.h>
#include <pthread.h>
#include <string.h>
#include <stdlib.h>
#include <stdint.h>

enum {BLOCK=32768, REPS=8, MARK=7};
static char pattern[BLOCK];
static const char mark[]="prefix!";
static void *consume(void *handle) {
    int fd=*(int *)handle;
    char block[177];
    size_t offset=0;
    uint64_t h=0;
    for(;;){
        ssize_t n=read(fd,block,sizeof block);
        if(n<0)return (void *)1;
        if(!n)break;
        for(ssize_t i=0;i<n;i++,offset++){
            size_t pos=offset%(BLOCK+MARK);
            if(block[i]!=(pos<MARK ? mark[pos]:pattern[pos-MARK]))return (void *)2;
            h=h*29+(unsigned char)block[i];
        }
    }
    if(offset!=REPS*(BLOCK+MARK)||close(fd))return (void *)3;
    printf("pipe bytes:%zu digest:%llx\n",offset,(unsigned long long)h);
    return NULL;
}
static int logical(void) {
    int fd[2];
    if(pipe(fd))return 1;
    for(int i=0;i<BLOCK;i++)pattern[i]=(char)((i*97+88)&255);
    pthread_t reader;
    if(pthread_create(&reader,NULL,consume,fd))return 2;
    FILE *f=fdopen(fd[1],"w");if(!f)return 3;
    for(int i=0;i<REPS;i++){
        if(fwrite(mark,1,MARK,f)!=MARK||fwrite(pattern,1,BLOCK,f)!=BLOCK)return 4;
    }
    if(fclose(f))return 5;
    void *result=NULL;
    return pthread_join(reader,&result)||result;
}
static int backpressure(void) {
    // Candidate rollback profile only: Linux returns EAGAIN without touching
    // the already-full pipe. Old accepted prefix remains available for flush.
    int fd[2];
    if(pipe2(fd,O_NONBLOCK))return 6;
    char padding[1024]={0};
    size_t total=0;
    for(unsigned i=0;i<128;i++){
        ssize_t n=write(fd[1],padding,sizeof padding);
        if(n<=0)break;
        total+=(size_t)n;
    }
    if(!total||errno!=EAGAIN)return 7;
    FILE *f=fdopen(fd[1],"w");if(!f)return 8;
    if(fwrite(mark,1,MARK,f)!=MARK||fwrite(pattern,1,BLOCK,f)!=0||
       !ferror(f)||feof(f)||errno!=EAGAIN||__fpending(f)!=MARK)return 9;
    while(total){
        ssize_t n=read(fd[0],padding,sizeof padding);
        if(n<=0)return 10;
        total-=(size_t)n;
    }
    clearerr(f);
    if(fflush(f)||fclose(f))return 11;
    if(read(fd[0],padding,sizeof padding)!=MARK||memcmp(padding,mark,MARK)||close(fd[0]))return 12;
    return 0;
}
int main(int argc,char **argv){
    (void)argv;
    return argc>1 ? backpressure():logical();
}
