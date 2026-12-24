#define _GNU_SOURCE 1
#include <stdio.h>
#include <stdio_ext.h>
#include <sys/uio.h>
#include <errno.h>
#include <string.h>
#include <unistd.h>

static unsigned mode,hits,plain;
static int target;
ssize_t __real_writev(int,const struct iovec *,int);
ssize_t __real_write(int,const void *,size_t);
ssize_t __wrap_writev(int fd,const struct iovec *vec,int n) {
    if (fd!=target||!mode)return __real_writev(fd,vec,n);
    ++hits;
    if(n!=2||vec[1].iov_len!=20){errno=EBADF;return -1;}
    if(mode==1){
        if(hits==1){errno=EINTR;return -1;}
        if(hits==2&&vec[0].iov_len==5)return __real_write(fd,vec[0].iov_base,2);
        if(hits==3&&vec[0].iov_len==3){errno=ENOSPC;return -1;}
    } else if(mode==2)return 0;
    else if(mode==3&&vec[0].iov_len==5) {
        struct iovec part[]={vec[0],{vec[1].iov_base,3}};
        return __real_writev(fd,part,2);
    } else if(mode==4)return (ssize_t)(vec[0].iov_len+vec[1].iov_len+1);
    errno=EBADF;return -1;
}
ssize_t __wrap_write(int fd,const void *p,size_t n) {
    if (fd==target && mode==3) {++plain;errno=EAGAIN;return -1;}
    return __real_write(fd,p,n);
}
int main(int argc,char **argv) {
    if(argc!=2)return 16;
    const unsigned scenario=(unsigned)(argv[1][0]-'0');
    FILE *f=tmpfile(); if(!f)return 1;
    char storage[20];
    target=fileno(f);
    if(setvbuf(f,storage,_IOFBF,sizeof storage)||fwrite("ABCDE",1,5,f)!=5||__fpending(f)!=5)return 2;
    mode=scenario;
    size_t got=fwrite("0123456789abcdefghij",2,10,f);
    mode=0;
    if(!ferror(f)||feof(f))return 3;
    if(scenario==1 && (got||hits!=3||errno!=ENOSPC||__fpending(f)!=3))return 4;
    if((scenario==2||scenario==4) && (got||hits!=1||errno!=EIO||__fpending(f)!=5))return 5;
    if(scenario==3 && (got!=1||hits!=1||plain!=1||errno!=EAGAIN||__fpending(f)))return 6;
    clearerr(f);
    if(fflush(f)||__fpending(f)||fseek(f,0,SEEK_SET))return 7;
    char bytes[9]={0};
    size_t n=fread(bytes,1,sizeof bytes,f);
    if(scenario==3 ? (n!=8||memcmp(bytes,"ABCDE012",8)) : (n!=5||memcmp(bytes,"ABCDE",5)))return 8;
    return fclose(f)!=0;
}
