#define _GNU_SOURCE 1
#include <stdio.h>
#include <unistd.h>
#include <pthread.h>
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
int main(void) { return logical(); }
