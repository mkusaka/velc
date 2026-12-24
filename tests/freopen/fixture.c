#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdio_ext.h>
#include <errno.h>
#include <fcntl.h>
#include <wchar.h>
#include <stdlib.h>
#include <unistd.h>
#include <pthread.h>
#include <stdatomic.h>
#include <time.h>
#include <string.h>

static int close_count;
static int close_cookie(void *cookie) {if(cookie!=&close_count)return -1;return ++close_count-1;}
static int same_fd(FILE *f) {
    int fd=fileno(f);
    if(fputs("abc",f)<0||fseek(f,0,SEEK_SET)||fgetc(f)!='a'||ungetc('!',f)!='!')return 1;
    if(fcntl(fd,F_SETFL,O_NONBLOCK)||ftell(f)!=0)return 2;
    FILE *again=freopen(NULL,"a+e",f);
    if(!again){printf("seekable reopen failed errno=%d\n",errno);return 0;}
    int status=fcntl(fd,F_GETFL),desc=fcntl(fd,F_GETFD);
    printf("seekable pos=%ld append=%d nonblock=%d cloexec=%d r=%d w=%d oriented=%d fd=%d\n",ftell(again),
        !!(status&O_APPEND),!!(status&O_NONBLOCK),!!(desc&FD_CLOEXEC),__freading(again),__fwriting(again),
        fwide(again,0),fileno(again)==fd);
    if(fputc('Z',again)==EOF||fflush(again)||fseek(again,0,SEEK_SET))return 3;
    char out[5]={0};
    if(fread(out,1,4,again)!=4||fgetc(again)!=EOF)return 4;
    __fseterr(again); /* independently set both flags for the transition */
    FILE *ro=freopen(NULL,"r",again);
    if(!ro){printf("access reopen failed errno=%d\n",errno);return 0;}
    printf("access name=%s eof=%d err=%d readable=%d writable=%d cloexec=%d before=%ld\n",out,!!feof(ro),
        !!ferror(ro),__freadable(ro),__fwritable(ro),!!(fcntl(fd,F_GETFD)&FD_CLOEXEC),ftell(ro));
    clearerr(ro);
    if(fseek(ro,1,SEEK_SET)||fgetc(ro)!='b')return 5;
    if(!freopen(NULL,"w+x",ro)||fseek(ro,0,SEEK_SET)||fgetc(ro)!='a')return 5;
    printf("write-mode same inode no truncation append=%d\n",!!(fcntl(fd,F_GETFL)&O_APPEND));
    if(fclose(ro))return 5;
    return 0;
}
static int read_pipe(void) {
    int fds[2];
    if(pipe2(fds,O_NONBLOCK)||write(fds[1],"abc",3)!=3||close(fds[1]))return 6;
    FILE *f=fdopen(fds[0],"r");
    if(!f||fgetc(f)!='a'||__freadahead(f)!=2)return 7;
    errno=0;
    FILE *again=freopen(NULL,"r",f);
    int err=errno;
    if(!again){printf("pipe reopen failed errno=%d\n",err);return 0;}
    int nonblock=!!(fcntl(fds[0],F_GETFL)&O_NONBLOCK), c=fgetc(again);
    printf("pipe same=%d errno=%d nonblock=%d read=%d eof=%d err=%d\n",
        fileno(again)==fds[0],err,nonblock,c,!!feof(again),!!ferror(again));
    return fclose(again)!=0;
}
static int no_fd(void) {
    FILE *f=fopencookie(&close_count,"r",(cookie_io_functions_t){.close=close_cookie});
    if(!f)return 8;
    errno=0;
    FILE *again=freopen(NULL,"r",f);
    printf("cookie success=%d errno=%d close=%d\n",again!=NULL,errno,close_count);
    if(again)return fclose(again)!=0;
    char *published=NULL;size_t size=0;
    f=open_memstream(&published,&size);
    if(!f||fputs("retained",f)<0)return 9;
    errno=0;
    again=freopen(NULL,"w",f);
    const int failcode=errno;
    if(again||size!=8||strcmp(published,"retained"))return 10;
    printf("growing memstream published=%zu errno=%d\n",size,failcode);
    free(published);
    return 0;
}
static int handoff[2];
static atomic_bool done;
static FILE *shared;
static void *worker(void *unused) {
    (void)unused;
    if(write(handoff[1],"x",1)!=1)return (void *)1;
    FILE *result=freopen(NULL,"a+",shared);
    atomic_store(&done,1);
    return result==shared ? NULL:(void *)2;
}
static int lock_roundtrip(void) {
    pthread_t thread;
    if(pipe(handoff))return 12;
    shared=tmpfile(); if(!shared)return 13;
    flockfile(shared);
    if(pthread_create(&thread,NULL,worker,NULL))return 14;
    char marker;
    if(read(handoff[0],&marker,1)!=1||marker!='x')return 15;
    struct timespec slice={0,10000000};
    if(nanosleep(&slice,NULL)||atomic_load(&done))return 16;
    funlockfile(shared);
    void *status=NULL;
    if(pthread_join(thread,&status)||status||!atomic_load(&done))return 17;
    printf("flockfile gates reopen until owner release\n");
    return fclose(shared)||close(handoff[0])||close(handoff[1]);
}
int main(void) {
    FILE *f=tmpfile();if(!f)return 90;
    int a=same_fd(f),b=read_pipe(),c=no_fd();
    return a||b||c||lock_roundtrip();
}
