#define _GNU_SOURCE 1
#include <stdio.h>
#include <pthread.h>
#include <stdatomic.h>
#include <unistd.h>
#include <string.h>
#include <stdlib.h>

enum { workers=4, rounds=150 };
static atomic_int remaining=workers, running;
static int started[2], proceed[2];
static int yield_close(void *data){
    char ack;
    if(data!=started || write(started[1],"c",1)!=1 || read(proceed[0],&ack,1)!=1 || ack!='s')return -1;
    return 0;
}
static void *cookie_owner(void *unused){
    (void)unused;
    FILE *f=fopencookie(started,"r",(cookie_io_functions_t){.close=yield_close});
    if(!f||fclose(f))return (void *)1;
    return NULL;
}
static void one_stream(void){
    char *bytes=NULL; size_t size=0;
    FILE *f=open_memstream(&bytes,&size);
    if(!f||fwrite("stream\n",1,7,f)!=7||fclose(f)||size!=7||memcmp(bytes,"stream\n",8))abort();
    free(bytes);
}
static void *write_streams(void *unused) {
    (void)unused;
    while(!atomic_load(&running)) {}
    for(int i=0;i<rounds;i++)one_stream();
    atomic_fetch_sub(&remaining,1);
    return NULL;
}
int main(void) {
    pthread_t closer,id[workers];char ack;void *rc=NULL;
    if(pipe(started)||pipe(proceed)||pthread_create(&closer,NULL,cookie_owner,NULL))return 1;
    if(read(started[0],&ack,1)!=1||ack!='c')return 2;
    one_stream(); // Independent legitimate FILE while cookie close waits.
    if(write(proceed[1],"s",1)!=1||pthread_join(closer,&rc)||rc)return 3;
    for(int i=0;i<2;i++)if(close(started[i])||close(proceed[i]))return 4;
    for(int i=0;i<workers;i++)if(pthread_create(id+i,NULL,write_streams,NULL))return 5;
    atomic_store(&running,1);
    do { if(fflush(NULL))return 6; } while(atomic_load(&remaining));
    for(int i=0;i<workers;i++)if(pthread_join(id[i],NULL))return 7;
    puts("independent cookie close, 600 valid open/write/close lifetimes and global flush");
    return 0;
}
