#define _GNU_SOURCE 1
#include <errno.h>
#include <netinet/in.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <unistd.h>

#define C(p) do { if(!(p)){fprintf(stderr,"fixture line %d errno %d\n",__LINE__,errno);_Exit(94);} } while(0)
static void ordinary(int fd)
{
    int expected=-88;
    errno=135;
    const int ir=ioctl(fd,SIOCATMARK,&expected),ie=errno;
    errno=135;
    const int r=sockatmark(fd),e=errno;
    if(ir<0)C(r==-1&&e==ie);
    else C(r==expected&&e==135);
}
static int same(struct sockaddr_in a,struct sockaddr_in b)
{
    return a.sin_family==b.sin_family&&a.sin_port==b.sin_port&&a.sin_addr.s_addr==b.sin_addr.s_addr;
}
static int name(int fd,struct sockaddr_in *a,int peer)
{
    socklen_t n=sizeof(*a);
    const int rc=peer?getpeername(fd,(struct sockaddr *)a,&n):getsockname(fd,(struct sockaddr *)a,&n);
    return rc==0&&n==sizeof(*a);
}
int main(void)
{
    errno=0;C(sockatmark(-1)==-1&&errno==EBADF);
    int pipefd[2];C(pipe(pipefd)==0);
    errno=0;C(sockatmark(pipefd[0])==-1&&errno==ENOTTY);
    C(close(pipefd[0])==0&&close(pipefd[1])==0);
    int unixs[2],attempts=0;
    const int modes[]={SOCK_STREAM,SOCK_DGRAM};
    for(unsigned i=0;i<sizeof(modes)/sizeof(*modes);++i){
        if(socketpair(AF_UNIX,modes[i]|SOCK_CLOEXEC,0,unixs)<0)continue;
        ordinary(unixs[0]);ordinary(unixs[1]);
        C(close(unixs[0])==0&&close(unixs[1])==0);
        ++attempts;
    }
    printf("local invalid descriptors and %d owned UNIX socketpair modes\n",attempts);
    int l=socket(AF_INET,SOCK_STREAM|SOCK_CLOEXEC,0);
    if(l<0)return 77;
    struct sockaddr_in local={.sin_family=AF_INET,.sin_port=0,.sin_addr={.s_addr=htonl(INADDR_LOOPBACK)}};
    if(bind(l,(struct sockaddr *)&local,sizeof(local))<0){close(l);return 77;}
    C(listen(l,1)==0&&name(l,&local,0));
    C(local.sin_family==AF_INET && local.sin_addr.s_addr==htonl(INADDR_LOOPBACK) && local.sin_port);
    int c=socket(AF_INET,SOCK_STREAM|SOCK_CLOEXEC,0);
    if(c<0){close(l);return 77;}
    if(connect(c,(struct sockaddr *)&local,sizeof(local))<0){close(c);close(l);return 77;}
    struct sockaddr_in remote={0};socklen_t n=sizeof(remote);
    int server=accept(l,(struct sockaddr *)&remote,&n);C(server>=0&&n==sizeof(remote));
    struct sockaddr_in a={0},b={0},d={0},e={0};
    C(name(c,&a,0)&&name(c,&b,1)&&name(server,&d,0)&&name(server,&e,1));
    // Do not send any bytes until both halves and ephemeral ports are
    // independently verified as those connected by this very fixture.
    C(same(remote,a)&&same(e,a)&&same(b,local)&&same(d,local));
    C(a.sin_family==AF_INET&&a.sin_addr.s_addr==htonl(INADDR_LOOPBACK)&&a.sin_port);
    errno=135;C(sockatmark(server)==0&&errno==135);
    C(send(c,"a",1,0)==1);
    if(send(c,"!",1,MSG_OOB)<0){close(server);close(c);close(l);return 77;}
    C(send(c,"b",1,0)==1);
    struct pollfd urgent={.fd=server,.events=POLLPRI};
    C(poll(&urgent,1,1000)==1 && (urgent.revents&POLLPRI));
    char byte;
    errno=135;C(sockatmark(server)==0&&errno==135);
    C(recv(server,&byte,1,0)==1&&byte=='a');
    errno=135;C(sockatmark(server)==1&&errno==135);
    C(recv(server,&byte,1,MSG_OOB)==1&&byte=='!');
    C(recv(server,&byte,1,0)==1&&byte=='b');
    errno=135;C(sockatmark(server)==0&&errno==135);
    C(close(server)==0&&close(c)==0&&close(l)==0);
    puts("native urgent mark 0 -> 1 -> 0 on verified owned loopback pair, errno unchanged");
    return 0;
}
