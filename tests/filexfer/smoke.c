#define _GNU_SOURCE
#define _LARGEFILE64_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/sendfile.h>
#include <sys/stat.h>
#include <unistd.h>
static unsigned char data[4096],got[4096];
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
int main(void){
 _Static_assert(sizeof(off_t)==8 && sizeof(off64_t)==8 && sizeof(ssize_t)==8,"native LP64");
 int src=open("input",O_RDWR|O_CREAT|O_EXCL,0600);
 int dst=open("copy",O_RDWR|O_CREAT|O_EXCL,0600);
 int out=open("send",O_RDWR|O_CREAT|O_EXCL,0600);
 K(src>=0 && dst>=0 && out>=0);
 for(size_t i=0;i<sizeof data;i++)data[i]=(unsigned char)((i*113u+(i>>8)*31u)%251u);
 K(write(src,data,sizeof data)==sizeof data);
 K(lseek(src,13,SEEK_SET)==13 && lseek(dst,17,SEEK_SET)==17);
 off_t from=7,to=123;
 K(copy_file_range(src,&from,dst,&to,64,0)==64 && from==71 && to==187);
 K(lseek(src,0,SEEK_CUR)==13 && lseek(dst,0,SEEK_CUR)==17);
 K(pread(dst,got,64,123)==64 && !memcmp(got,data+7,64));
 K(copy_file_range(src,0,dst,0,23,0)==23);
 K(lseek(src,0,SEEK_CUR)==36 && lseek(dst,0,SEEK_CUR)==40);
 K(pread(dst,got,23,17)==23 && !memcmp(got,data+13,23));
 from=4088;to=192;
 K(copy_file_range(src,&from,dst,&to,31,0)==8 && from==4096 && to==200);
 K(copy_file_range(src,&from,dst,&to,31,0)==0 && from==4096 && to==200);
 from=7;to=123;errno=0;
 K(copy_file_range(src,&from,dst,&to,3,1)==-1 && errno==EINVAL && from==7 && to==123);
 errno=0;K(copy_file_range(-1,0,dst,0,3,0)==-1 && errno==EBADF);
 off_t sent=9;
 K(sendfile64(out,src,&sent,53)==53 && sent==62 && lseek(src,0,SEEK_CUR)==36);
 K(lseek(out,0,SEEK_CUR)==53 && pread(out,got,53,0)==53 && !memcmp(got,data+9,53));
 K(sendfile(out,src,0,17)==17 && lseek(src,0,SEEK_CUR)==53 && lseek(out,0,SEEK_CUR)==70);
 K(pread(out,got,17,53)==17 && !memcmp(got,data+36,17));
 sent=4093;
 K(sendfile(out,src,&sent,26)==3 && sent==4096 && sendfile(out,src,&sent,26)==0);
 errno=0;K(sendfile(-1,src,&sent,3)==-1 && errno==EBADF && sent==4096);
 errno=ENXIO;
 K(posix_fadvise(src,0,sizeof data,POSIX_FADV_SEQUENTIAL)==0 && errno==ENXIO);
 K(posix_fadvise(src,0,0,INT_MAX)==EINVAL && errno==ENXIO);
 K(posix_fadvise(-1,0,sizeof data,POSIX_FADV_NORMAL)==EBADF && errno==ENXIO);
 K(readahead(src,16,32)==0 && lseek(src,0,SEEK_CUR)==53);
 errno=0;K(readahead(-1,0,32)==-1 && errno==EBADF);
 struct stat st;
 K(fstat(dst,&st)==0 && st.st_size==200);
 K(fallocate64(dst,FALLOC_FL_KEEP_SIZE,4096,4096)==0 && fstat(dst,&st)==0 && st.st_size==200);
 errno=ENXIO;
 K(posix_fallocate64(dst,8192,4096)==0 && errno==ENXIO && fstat(dst,&st)==0 && st.st_size==12288);
 K(pread(dst,got,16,8192)==16 && !memcmp(got,(unsigned char[16]){0},16));
 K(posix_fallocate(-1,0,8)==EBADF && errno==ENXIO);
 K(posix_fallocate(dst,0,0)==EINVAL && errno==ENXIO);
 errno=0;K(fallocate(dst,0,0,0)==-1 && errno==EINVAL);
 K(sync_file_range(dst,0,256,SYNC_FILE_RANGE_WAIT_BEFORE|SYNC_FILE_RANGE_WRITE|SYNC_FILE_RANGE_WAIT_AFTER)==0);
 errno=0;K(sync_file_range(dst,0,16,8)==-1 && errno==EINVAL);
 K(close(src)==0 && close(dst)==0 && close(out)==0);
 K(unlink("input")==0 && unlink("copy")==0 && unlink("send")==0);
 puts("file transfer, offset/short-copy semantics, private range allocation/read/writeback and errno");
 return 79;
}
