#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/uio.h>

static int alloc_fault, io_fd=-1, read_mode, write_mode, read_hits, write_hits, readv_hits;

void *__real_malloc(size_t n);
void *__wrap_malloc(size_t n) {
    if (alloc_fault) {errno=ENOMEM;return NULL;}
    return __real_malloc(n);
}
ssize_t __real_read(int fd,void *p,size_t n);
ssize_t __wrap_read(int fd,void *p,size_t n) {
    if(fd!=io_fd)return __real_read(fd,p,n);
    int k=read_hits++;
    if(read_mode && k==0){errno=EINTR;return -1;}
    if(read_mode==2 && k>=2){errno=EIO;return -1;}
    return __real_read(fd,p,read_mode && n>2?2:n);
}
ssize_t __real_readv(int fd, const struct iovec *v, int n);
ssize_t __wrap_readv(int fd, const struct iovec *v, int n) {
    if(fd!=io_fd)return __real_readv(fd,v,n);
    if(n!=2 || !v[0].iov_len || v[1].iov_len!=BUFSIZ)_Exit(127);
    int k=readv_hits++;
    if(read_mode && k==0){errno=EINTR;return -1;}
    if(read_mode==2 && k>=2){errno=EIO;return -1;}
    if(!read_mode)return __real_readv(fd,v,n);
    size_t limit=read_mode==3?4u:2u;
    struct iovec limited[2]={v[0],v[1]};
    if(limited[0].iov_len>limit)limited[0].iov_len=limit;
    limit-=limited[0].iov_len;
    if(limited[1].iov_len>limit)limited[1].iov_len=limit;
    return __real_readv(fd,limited,2);
}
ssize_t __real_write(int fd,const void *p,size_t n);
ssize_t __wrap_write(int fd,const void *p,size_t n) {
    if(fd!=io_fd)return __real_write(fd,p,n);
    int k=write_hits++;
    if(write_mode==1 && k==0){errno=EINTR;return -1;}
    if(write_mode==1 && k>=2){errno=ENOSPC;return -1;}
    if(write_mode==2)return 0;
    return __real_write(fd,p,write_mode && n>3?3:n);
}

int main(int argc,char **argv){
    if(argc!=2)return 110;
    const char *path=argv[1];
    int fd=open(path,O_RDWR|O_CREAT|O_TRUNC,0600);
    if(fd<0)return 111;
    alloc_fault=1;
    if(fdopen(fd,"r+") || errno!=ENOMEM)return 112;
    alloc_fault=0;
    if(write(fd,"abcde",5)!=5 || close(fd)!=0)return 113;

    alloc_fault=1;
    if(fopen(path,"r+") || errno!=ENOMEM)return 114;
    alloc_fault=0;
    int restored=open(path,O_RDWR);
    if(restored!=fd)return 115; // fopen released exactly the fd it opened
    FILE *f=fdopen(restored,"r+");
    if(!f||setvbuf(f,NULL,_IONBF,0)!=0)return 116;
    unsigned char b[8];
    memset(b,'!',8);
    io_fd=restored;
    read_mode=1;
    if(fread(b,2,4,f)!=2 || read_hits!=5 || memcmp(b,"abcde!!!",8) ||ferror(f)||!feof(f))return 117;
    if(fread(b,1,1,f)!=0||read_hits!=5)return 118; // sticky until clearerr
    clearerr(f);
    if(feof(f)||ferror(f)||lseek(restored,0,SEEK_SET)!=0)return 119;
    read_hits=0;
    read_mode=2;
    memset(b,'!',8);
    if(fread(b,2,4,f)!=1 || read_hits!=3 || memcmp(b,"ab!!!!!!",8) ||!ferror(f)||feof(f)||errno!=EIO)return 120;
    clearerr(f);
    if(feof(f)||ferror(f)||lseek(restored,0,SEEK_SET)!=0)return 121;

    write_mode=1;
    if(fwrite("XYZuvw",2,3,f)!=1 || write_hits!=3 || !ferror(f)||feof(f)||errno!=ENOSPC)return 122;
    clearerr(f);
    write_mode=2;
    if(fprintf(f,"%s","z")!=EOF||!ferror(f)||errno!=EIO)return 124;
    clearerr(f);
    if(ferror(f)||fclose(f)!=0)return 125;
    if(unlink(path)!=0)return 126;

    io_fd=-1;
    restored=open(path,O_RDWR|O_CREAT|O_EXCL,0600);
    if(restored<0||write(restored,"abcde",5)!=5||lseek(restored,0,SEEK_SET)!=0)return 128;
    f=fdopen(restored,"r+");
    if(!f)return 129;
    io_fd=restored;
    read_mode=3;
    read_hits=readv_hits=write_hits=0;
    memset(b,'!',8);
    if(fread(b,1,2,f)!=2||memcmp(b,"ab!!!!!!",8)||readv_hits!=2||read_hits||feof(f)||ferror(f))return 130;
    if(fgetc(f)!='c'||fgetc(f)!='d'||readv_hits!=2||read_hits||ftell(f)!=4)return 131;
    if(fseek(f,0,SEEK_SET)!=0)return 132;

    read_mode=1;
    readv_hits=0;
    memset(b,'!',8);
    if(fread(b,2,4,f)!=2||memcmp(b,"abcde!!!",8)||readv_hits!=5||read_hits||!feof(f)||ferror(f))return 133;
    if(fread(b,1,1,f)!=0||readv_hits!=5||read_hits)return 134;
    clearerr(f);
    if(fseek(f,0,SEEK_SET)!=0)return 135;
    read_mode=2;
    readv_hits=0;
    memset(b,'!',8);
    if(fread(b,2,4,f)!=1||memcmp(b,"ab!!!!!!",8)||readv_hits!=3||read_hits||feof(f)||!ferror(f)||errno!=EIO)return 136;
    clearerr(f);
    if(fseek(f,0,SEEK_SET)!=0)return 137;

    write_mode=1;
    if(fwrite("XYZuvw",2,3,f)!=3||write_hits||ferror(f))return 138;
    if(fflush(f)!=EOF||write_hits!=3||!ferror(f)||errno!=ENOSPC)return 139;
    if(pread(restored,b,8,0)!=5||memcmp(b,"XYZde",5))return 140;
    clearerr(f);
    write_mode=0;
    if(fflush(f)!=0||write_hits!=4||ferror(f))return 141;
    if(pread(restored,b,8,0)!=6||memcmp(b,"XYZuvw",6))return 142;
    write_mode=2;
    if(fputc('z',f)!='z'||write_hits!=4||fflush(f)!=EOF||write_hits!=5||!ferror(f)||errno!=EIO)return 143;
    clearerr(f);
    write_mode=0;
    if(fflush(f)!=0||write_hits!=6||pread(restored,b,8,0)!=7||memcmp(b,"XYZuvwz",7))return 144;
    if(fclose(f)!=0)return 145;
    return unlink(path)!=0?146:0;
}
