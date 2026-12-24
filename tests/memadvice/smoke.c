#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static int denied(int e) { return e==EPERM || e==ENOMEM || e==EAGAIN || e==ENOSYS || e==EACCES; }
int main(void) {
 long ps=sysconf(_SC_PAGESIZE);K(ps==4096);size_t p=(size_t)ps;
 unsigned char *a=mmap(0,2*p,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
 K(a!=MAP_FAILED);
 memset(a,0x5d,2*p);
 unsigned char v[4]={0x9a,0xaa,0xaa,0x9a};
 K(mincore(a,2*p,v+1)==0 && v[0]==0x9a && v[3]==0x9a);
 /* Residency bits are not compared. They are kernel and cache dependent. */
 errno=0;K(mincore(a+1,p,v+1)==-1 && errno==EINVAL);
 errno=ENXIO;
 K(posix_madvise(a,p,POSIX_MADV_DONTNEED)==0 && errno==ENXIO &&
   posix_madvise(a+1,p,POSIX_MADV_DONTNEED)==0 && errno==ENXIO);
 for(size_t i=0;i<2*p;i++)K(a[i]==0x5d);
 K(posix_madvise(a+1,p,POSIX_MADV_WILLNEED)==EINVAL && errno==ENXIO);
 K(posix_madvise(a,p,-1)==EINVAL && errno==ENXIO);
 errno=0;K(madvise(a,p,-1)==-1 && errno==EINVAL);
 K(madvise(a,p,MADV_DONTNEED)==0);
 for(size_t i=0;i<p;i++)K(a[i]==0 && a[p+i]==0x5d);
 errno=ENXIO;int lr=mlock(a,p);int le=errno;
 K((lr==0 && le==ENXIO)||(lr==-1 && denied(le)));
 if(lr==0)K(munlock(a,p)==0);
 errno=ENXIO;int fr=mlock2(a,p,0);int fe=errno;
 K((fr==0 && fe==ENXIO)||(fr==-1 && denied(fe)));
 if(fr==0)K(munlock(a,p)==0);
 errno=ENXIO;int or=mlock2(a,p,MLOCK_ONFAULT);int oe=errno;
 K((or==0 && oe==ENXIO)||(or==-1 && denied(oe)));
 if(or==0)K(munlock(a,p)==0);
 errno=0;K(mlock2(a,p,0x80000000U)==-1 && (errno==EINVAL || denied(errno)));
 K(munmap(a,2*p)==0);
 int fd=open("owned-page",O_RDWR|O_CREAT|O_EXCL,0600);
 K(fd>=0 && ftruncate(fd,(off_t)p)==0);
 char *s=mmap(0,p,PROT_READ|PROT_WRITE,MAP_SHARED,fd,0);
 K(s!=MAP_FAILED);
 memcpy(s,"only-our-page",14);
 K(msync(s,p,MS_SYNC)==0);
 char got[14];K(pread(fd,got,sizeof got,0)==sizeof got && !memcmp(got,"only-our-page",14));
 errno=0;K(msync(s+1,p-1,MS_SYNC)==-1 && errno==EINVAL);
 errno=0;K(msync(s,p,MS_SYNC|MS_ASYNC)==-1 && errno==EINVAL);
 K(munmap(s,p)==0 && close(fd)==0 && unlink("owned-page")==0);
 printf("mapping effects and errno; mlock=%d/%d mlock2(flags0)=%d/%d mlock2(onfault)=%d/%d\n",lr,lr?le:0,fr,fr?fe:0,or,or?oe:0);
 return 81;
}
