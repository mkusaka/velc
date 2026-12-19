#include <sys/sysinfo.h>
#include <unistd.h>
#include <errno.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#define REQ(x) do {if (!(x)) {fprintf(stderr,"sysinfo line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
int main(void) {
 struct {unsigned long before;struct sysinfo info;unsigned long after;} frame;
 memset(&frame,0xa7,sizeof frame);
 errno=71;
 REQ(!sysinfo(&frame.info)&&errno==71);
 const unsigned char *b=(const unsigned char *)&frame;
 for(size_t i=0;i<offsetof(__typeof__(frame),info);i++)REQ(b[i]==0xa7);
 for(size_t i=offsetof(__typeof__(frame),info)+112;i<sizeof frame;i++)REQ(b[i]==0xa7);
 struct sysinfo *s=&frame.info;
 REQ(s->totalram>0 && s->freeram<=s->totalram);
 unsigned long norm=s->mem_unit?s->mem_unit:1;
 long total=get_phys_pages(),avail=get_avphys_pages();
 REQ(total>0 && (unsigned long)total==(s->totalram*norm)/4096 && avail>=0 && avail<=total && errno==71);
 REQ(get_nprocs_conf()==sysconf(_SC_NPROCESSORS_CONF) &&
     get_nprocs()==sysconf(_SC_NPROCESSORS_ONLN) && get_nprocs()>0 && errno==71);
 REQ(sysinfo(NULL)==-1 && errno==EFAULT);
 puts("sysinfo native prefix/tail and capacity selectors passed");return 106;
}
