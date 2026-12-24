#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdio_ext.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int trapped=-1, trap_hits, cookies_seek, cookies_close;
/* The candidate calls lseek and musl its own name for it. */
off_t __real_lseek(int,off_t,int);
off_t __real___lseek(int,off_t,int) __attribute__((weak));
static int trap(int fd) {
    if(fd!=trapped)return 0;
    trap_hits++;errno=EIO;
    return 1;
}
off_t __wrap_lseek(int fd,off_t off,int whence) {
    return trap(fd)?-1:__real_lseek(fd,off,whence);
}
off_t __wrap___lseek(int fd,off_t off,int whence) {
    return trap(fd)?-1:__real___lseek(fd,off,whence);
}
static ssize_t c_read(void *cookie,char *dst,size_t cap) {
    int *pos=cookie;
    size_t n=3-(size_t)*pos;
    if(n>cap)n=cap;
    memcpy(dst,"abc"+*pos,n);
    *pos+=(int)n;
    return (ssize_t)n;
}
static int c_seek(void *cookie,off_t *offset,int whence) {
    (void)cookie;(void)offset;(void)whence;
    cookies_seek++;errno=ESPIPE;return -1;
}
static int c_close(void *cookie) {
    (void)cookie;
    cookies_close++;return 0;
}
static void ck(int ok,int line) {
    if(!ok){fprintf(stderr,"control line %d errno %d\n",line,errno);exit(1);}
}
#define CK(x) ck((x),__LINE__)

int main(void) {
    char name[]="owned-reopen-control.XXXXXX";
    int target=mkstemp(name);
    CK(target>=0 && write(target,"Zoo",3)==3);

    FILE *f=tmpfile();
    CK(f && fputs("abc",f)>=0 && fseek(f,0,SEEK_SET)==0);
    int oldfd=fileno(f);
    CK(oldfd>=0 && fgetc(f)=='a' && __freadahead(f)==2);
    errno=61;
    FILE *r=freopen(name,"r",f);
    int e=errno;
    CK(r && r==f && fileno(r)==oldfd && e==61 && fgetc(r)=='Z' && fclose(r)==0);
    printf("seekable named: success errno=%d\n",e);

    f=tmpfile();
    CK(f && fputs("abc",f)>=0 && fseek(f,0,SEEK_SET)==0);
    int fd=fileno(f);
    CK(fd>=0 && fgetc(f)=='a' && __freadahead(f)==2);
    trapped=fd;
    errno=61;
    r=freopen(name,"r",f);
    e=errno;
    trapped=-1;
    CK(r==f && e==EIO && trap_hits==1 && fileno(r)==fd);
    CK(fgetc(r)=='Z' && fclose(r)==0);
    printf("injected EIO named: success errno=%d\n",e);

    int pos=0;
    f=fopencookie(&pos,"r",(cookie_io_functions_t){.read=c_read,.seek=c_seek,.close=c_close});
    CK(f && fgetc(f)=='a' && __freadahead(f)==2);
    errno=61;
    r=freopen(name,"r",f);
    e=errno;
    CK(!r);
    printf("cookie named: failure errno=%d seek=%d close=%d\n",e,cookies_seek,cookies_close);

    char buffer[]="abc";
    f=fmemopen(buffer,sizeof buffer-1,"r");
    CK(f && fgetc(f)=='a' && __freadahead(f)==2);
    errno=61;
    r=freopen(name,"r",f);
    e=errno;
    CK(!r);
    printf("memory named: failure errno=%d\n",e);

    char out[4]={0};
    CK(pread(target,out,sizeof out,0)==3 && !strcmp(out,"Zoo"));
    CK(close(target)==0 && unlink(name)==0 && fflush(stdout)==0);
    return 0;
}
