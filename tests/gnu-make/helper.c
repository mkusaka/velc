#include <fcntl.h>
#include <unistd.h>
int main(void){const char s[]="owned fixture\n";int fd=open("result",O_WRONLY|O_CREAT|O_EXCL,0600);return fd<0||write(fd,s,sizeof(s)-1)!=sizeof(s)-1||close(fd);}
