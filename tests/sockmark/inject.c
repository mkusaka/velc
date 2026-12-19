#define _GNU_SOURCE 1
#include <errno.h>
#include <limits.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/ioctl.h>
#include <sys/socket.h>

#define C(p) do { if(!(p)){fprintf(stderr,"fixture line %d errno %d\n",__LINE__,errno);_Exit(94);} } while(0)
static int expected_fd,status,output,calls,err,write_word;
int __wrap_ioctl(int fd,int req,...)
{
    C(fd==expected_fd&&req==SIOCATMARK);
    va_list ap;va_start(ap,req);int *dest=va_arg(ap,int *);va_end(ap);
    C(dest);
    ++calls;
    if(write_word)*dest=output;
    if(err)errno=err;
    return status;
}
int main(void)
{
    expected_fd=-1;
    const int statuses[]={-1,-12,0,1,INT_MAX};
    const int outputs[]={INT_MIN,-7,0,1,2,INT_MAX};
    unsigned n=0;
    for(unsigned i=0;i<sizeof(statuses)/sizeof(*statuses);++i)
        for(unsigned j=0;j<sizeof(outputs)/sizeof(*outputs);++j){
            status=statuses[i];output=outputs[j];err=status<0?EINTR:0;
            for(write_word=(status>=0);write_word<=1;++write_word){
                errno=135;calls=0;
                const int r=sockatmark(expected_fd),e=errno;
                C(calls==1 && r==(status<0?-1:output) && e==(status<0?EINTR:135));
                ++n;
            }
        }
    printf("private injected ioctl: %u exact status/output cases, no native ioctl\n",n);
    return 0;
}
