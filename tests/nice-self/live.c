#define _XOPEN_SOURCE 700
#include <errno.h>
#include <stdio.h>
#include <sys/resource.h>
#include <unistd.h>

int main(void)
{
    errno=0;
    const int before=getpriority(PRIO_PROCESS,0);
    const int e0=errno;
    if(e0) { printf("live self query denied: errno %d\n",e0); return 77; }
    errno=0;
    const int result=nice(0);
    const int e1=errno;
    errno=0;
    const int after=getpriority(PRIO_PROCESS,0);
    if(errno || before!=after)return 90;
    if(result==-1 && e1) { printf("live no-change self set denied: errno %d\n",e1); return 77; }
    if(e1 || result!=before)return 91;
    puts("live own process nice(0): unchanged priority and errno");
    return 0;
}
