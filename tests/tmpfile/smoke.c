#define _GNU_SOURCE
#include <stdio.h>
#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#include <errno.h>
#include <string.h>
#define C(x,n) do{if(!(x))return n;}while(0)
int main(void) {
 FILE *p=tmpfile();
 C(p!=0,101);
 int fd=fileno(p);
 struct stat st;
 C(fd>=0 && fstat(fd,&st)==0 && S_ISREG(st.st_mode) && st.st_nlink==0 && (st.st_mode&0777)==0600,102);
 C(fcntl(fd,F_GETFD)==0 && (fcntl(fd,F_GETFL)&O_ACCMODE)==O_RDWR,103);
 C(fwrite("hello",1,5,p)==5 && fflush(p)==0 && fstat(fd,&st)==0 && st.st_size==5,104);
 C(fseek(p,0,SEEK_SET)==0 && fgetc(p)=='h' && fclose(p)==0,105);
 fd=creat("owned",0600);
 C(fd>=0 && close(fd)==0 && remove("owned")==0 && remove("owned")==-1 && errno==ENOENT,106);
 C(mkdir("owned-dir",0700)==0,107);
 int orig=open(".",O_RDONLY|O_DIRECTORY);
 fd=open("owned-dir",O_RDONLY|O_DIRECTORY);
 C(fd>=0 && orig>=0 && fchdir(fd)==0 && fchdir(orig)==0 && close(fd)==0 && close(orig)==0,108);
 C(fchdir(-1)==-1 && errno==EBADF && remove("owned-dir")==0,109);
 fd=memfd_create("velc-owned",MFD_CLOEXEC);
 C(fd>=0 && fcntl(fd,F_GETFD)==FD_CLOEXEC && fstat(fd,&st)==0 && st.st_nlink==0 && close(fd)==0,110);
 return 51;
}
