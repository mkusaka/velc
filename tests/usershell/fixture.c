#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
extern FILE *__real_fopen(const char *,const char *);
extern FILE *__real_fmemopen(void *,size_t,const char *);
extern int __real_fclose(FILE *);
extern ssize_t __real_getline(char **,size_t *,FILE *);

static char path[]="./owned-shell-list.XXXXXX";
static FILE *opened;
static unsigned attempts, fallbacks, closes, bad, lines;
static char *before, *after;
static size_t room_before, room_after;
static ssize_t count;
static int scenario;

FILE *__wrap_fopen(const char *name,const char *mode)
{
    ++attempts;
    if(strcmp(name,"/etc/shells")||strcmp(mode,"rbe")||opened){
        ++bad; errno=EINVAL; return NULL;
    }
    if(scenario){errno=ENOENT; return NULL;}
    /* Only the exclusively created fixture path goes to the actual fopen. */
    return opened=__real_fopen(path,mode);
}
FILE *__wrap_fmemopen(void *buf,size_t cap,const char *mode)
{
    static const char labels[]="/bin/sh\n/bin/csh\n";
    ++fallbacks;
    if(!scenario||opened||cap!=sizeof labels-1||strcmp(mode,"rb")||memcmp(buf,labels,cap)){
        ++bad; errno=EINVAL; return NULL;
    }
    if(scenario==2){errno=ENOMEM; return NULL;}
    return opened=__real_fmemopen(buf,cap,mode);
}
int __wrap_fclose(FILE *f)
{
    if(!opened||opened!=f)++bad;
    ++closes;
    opened=NULL;
    return __real_fclose(f);
}
ssize_t __wrap_getline(char **p,size_t *cap,FILE *f)
{
    if(!opened||f!=opened)++bad;
    ++lines;
    before=*p; room_before=*cap;
    count=__real_getline(p,cap,f);
    after=*p; room_after=*cap;
    if(count>0&&(!after||room_after<=(size_t)count))++bad;
    return count;
}

#define CHECK(c) do{if(!(c))return __LINE__;}while(0)
static int all(int fd,const void *raw,size_t n)
{
    const char *s=raw;
    while(n){
        ssize_t wrote=write(fd,s,n);
        if(wrote<0&&errno==EINTR)continue;
        if(wrote<=0)return 0;
        s+=wrote;n-=(size_t)wrote;
    }
    return 1;
}
int main(void)
{
    int fd=mkstemp(path);
    CHECK(fd>=0);
    static const char head[]="#not a row\n\n  #kept\n \nline\r\n\0visible\n#skipped again\n";
    static const char tail[]="last without LF";
    char long_row[2049]; memset(long_row,'x',sizeof long_row-1);
    long_row[sizeof long_row-1]='\n';
    CHECK(all(fd,head,sizeof head-1)&&all(fd,long_row,sizeof long_row)&&
          all(fd,tail,sizeof tail-1)&&!close(fd));

    endusershell(); CHECK(!attempts&&!closes);
    setusershell(); setusershell(); CHECK(attempts==1&&!lines&&!fallbacks);
    const char *p=getusershell();
    CHECK(p&&p==after&&!strcmp(p,"  #kept")&&lines==3&&count==8);
    setusershell(); CHECK(attempts==1);
    p=getusershell(); CHECK(p&&!strcmp(p," "));
    p=getusershell(); CHECK(p&&!strcmp(p,"line\r"));
    p=getusershell(); CHECK(p&&count==9&&!memcmp(p,"\0visible\0",9));

    p=getusershell();
    CHECK(p&&p==after&&count==(ssize_t)sizeof long_row&&room_after>=sizeof long_row+1);
    CHECK(room_after>room_before&&!memcmp(p,long_row,sizeof long_row-1)&&p[sizeof long_row-1]==0);
    p=getusershell();
    CHECK(p&&!strcmp(p,tail)&&count==(ssize_t)sizeof tail-1);
    CHECK(!getusershell()&&count==-1);
    setusershell(); CHECK(!getusershell()&&attempts==1&&closes==0&&count==-1);
    const char *warm=after; size_t capacity=room_after;
    endusershell(); endusershell(); CHECK(closes==1&&!opened);

    scenario=1;
    p=getusershell();
    CHECK(p&&!strcmp(p,"/bin/sh")&&attempts==2&&fallbacks==1&&before==warm&&room_before==capacity);
    setusershell(); CHECK(attempts==2&&fallbacks==1);
    p=getusershell(); CHECK(p&&!strcmp(p,"/bin/csh"));
    CHECK(!getusershell()&&count==-1);
    endusershell(); CHECK(closes==2&&!opened);

    scenario=2;
    errno=0; CHECK(!getusershell()&&errno==ENOMEM&&attempts==3&&fallbacks==2&&!opened);
    endusershell(); CHECK(closes==2&&!bad);
    scenario=0;
    p=getusershell(); CHECK(p&&!strcmp(p,"  #kept")&&attempts==4);
    endusershell(); CHECK(closes==3&&!bad);
    CHECK(!unlink(path));
    puts("native synthetic shell iterator cursor, extent, fallback and allocation reuse passed");
    return 0;
}
