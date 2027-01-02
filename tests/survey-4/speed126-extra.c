#define _GNU_SOURCE
#include <assert.h>
#include <crypt.h>
#include <dlfcn.h>
#include <errno.h>
#include <fnmatch.h>
#include <glob.h>
#include <iconv.h>
#include <inttypes.h>
#include <locale.h>
#include <pthread.h>
#include <search.h>
#include <semaphore.h>
#include <spawn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/random.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>

static int timed;
static uint64_t ticks(clockid_t id)
{
    struct timespec t;
    assert(!clock_gettime(id,&t));
    return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;
}
#define ROW(tag,n,clock,action,ok) do { \
    action; assert(ok); \
    if(timed) { uint64_t start=ticks(clock); for(unsigned i_=0;i_<(n);i_++){action;} \
        printf("%s %" PRIu64 " %u\n",tag,ticks(clock)-start,(unsigned)(n)); } \
    else puts(tag); \
} while(0)
#define RUN(tag,n,action,ok) ROW(tag,n,CLOCK_PROCESS_CPUTIME_ID,action,ok)
#define WALL(tag,n,action,ok) ROW(tag,n,CLOCK_MONOTONIC,action,ok)

static int order(const void *a,const void *b)
{
    int x=*(const int *)a,y=*(const int *)b;
    return (x>y)-(x<y);
}
static void search_rows(void)
{
    int values[256],seed[256],key=99; int *hit;
    for(int i=0;i<256;i++) seed[i]=(i*73)%256;
    RUN("qsort/16/permutation",2048,memcpy(values,seed,16*sizeof *values); qsort(values,16,sizeof *values,order),values[0]==0);
    RUN("qsort/256/permutation",256,memcpy(values,seed,sizeof values); qsort(values,256,sizeof *values,order),values[255]==255);
    RUN("bsearch/256/hit",8192,hit=bsearch(&key,values,256,sizeof *values,order),hit&&*hit==key);
    key=-1;
    RUN("bsearch/256/miss",8192,hit=bsearch(&key,values,256,sizeof *values,order),!hit);
    struct hsearch_data table={0}; ENTRY *entry; int rc;
    assert(hcreate_r(64,&table));
    char keys[32][16];
    for(int i=0;i<32;i++) {
        snprintf(keys[i],sizeof keys[i],"key-%d",i);
        assert(hsearch_r((ENTRY){keys[i],&values[i]},ENTER,&entry,&table));
    }
    RUN("hsearch_r/32/hit",8192,rc=hsearch_r((ENTRY){keys[19],NULL},FIND,&entry,&table),rc&&entry->data==&values[19]);
    RUN("hsearch_r/32/miss",8192,rc=hsearch_r((ENTRY){"missing-key",NULL},FIND,&entry,&table),!rc);
    hdestroy_r(&table);
}
static void encode_streams(void)
{
    char input[256], out[1024]; memset(input,'q',sizeof input);
    for(int i=1;i<256;i+=2) {input[i-1]=(char)0xc3;input[i]=(char)0xa9;}
    iconv_t cd=iconv_open("UTF-16LE","UTF-8"); assert(cd!=(iconv_t)-1);
    char *p,*q; size_t in,left,n;
    RUN("iconv/utf8-to-utf16le/256",1024,p=input; q=out; in=sizeof input; left=sizeof out; n=iconv(cd,&p,&in,&q,&left),!n&&!in&&q-out==256&&(unsigned char)out[0]==0xe9&&out[1]==0);
    assert(!iconv_close(cd));
    cd=iconv_open("UTF-8","ISO-8859-1"); assert(cd!=(iconv_t)-1);
    memset(input,0xe9,sizeof input);
    RUN("iconv/latin1-to-utf8/256",1024,p=input; q=out; in=sizeof input; left=sizeof out; n=iconv(cd,&p,&in,&q,&left),!n&&!in&&q-out==512&&(unsigned char)out[0]==0xc3);
    assert(!iconv_close(cd));
    assert(setlocale(LC_ALL,"C.UTF-8"));
    FILE *fp=fopen("input","r"); assert(fp);
    wchar_t wide[64]; wchar_t *w;
    wint_t cp;
    RUN("fgetwc/file/rewind",2048,rewind(fp); cp=fgetwc(fp),cp==L'1');
    RUN("fgetws/file/rewind",2048,rewind(fp); w=fgetws(wide,64,fp),w&&wide[15]==L'\n');
    fclose(fp);
    fp=fopen("/dev/null","w"); assert(fp);
    RUN("fputwc/UTF8/buffered",8192,cp=fputwc(L'\xe9',fp),cp==L'\xe9');
    assert(!fclose(fp));
    assert(setlocale(LC_ALL,"C"));
    fp=fopen("input","r"); assert(fp);
    char *line=NULL; size_t cap=0; ssize_t len;
    RUN("getdelim/newline/reuse/16",4096,rewind(fp); len=getdelim(&line,&cap,'\n',fp),len==16&&line[15]=='\n');
    fclose(fp);
    static char longline[4096]; memset(longline,'z',sizeof longline); longline[4095]=':';
    fp=fmemopen(longline,sizeof longline,"r"); assert(fp);
    RUN("getdelim/colon/reuse/4096",256,rewind(fp); len=getdelim(&line,&cap,':',fp),len==4096&&line[4095]==':');
    fclose(fp); free(line);
}
static void names_and_formats(void)
{
    struct tm tm={.tm_year=123,.tm_mon=8,.tm_mday=17,.tm_hour=19,.tm_min=10,.tm_sec=22,.tm_wday=0,.tm_yday=259};
    char out[512]; size_t n; int r; glob_t g;
    RUN("strftime/iso",8192,n=strftime(out,sizeof out,"%Y-%m-%d %H:%M:%S",&tm),n==19&&!strcmp(out,"2023-09-17 19:10:22"));
    RUN("strftime/names",8192,n=strftime(out,sizeof out,"%A %B %d %Y",&tm),n==24&&!strcmp(out,"Sunday September 17 2023"));
    RUN("fnmatch/star-class/hit",8192,r=fnmatch("files/x[0-9]*.c","files/x042.c",FNM_PATHNAME),!r);
    RUN("fnmatch/star-class/miss",8192,r=fnmatch("files/x[0-9]*.c","files/x042.h",FNM_PATHNAME),r==FNM_NOMATCH);
    RUN("glob/64/sorted",48,r=glob("files/x*.c",0,NULL,&g); assert(!r&&g.gl_pathc==64); globfree(&g),!r);
    RUN("glob/absent",128,r=glob("files/missing*",0,NULL,&g); if(!r)globfree(&g),r==GLOB_NOMATCH);
    RUN("snprintf/24-int-args",2048,r=snprintf(out,sizeof out,"%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d:%d",1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24),r==62&&out[61]=='4');
    FILE *fp=fopen("/dev/null","w"); assert(fp);
    RUN("fprintf/12-mixed-args",2048,r=fprintf(fp,"%s %d %.2f %s %d %.2f %s %d %.2f %s %d %.2f\n","a",1,1.25,"b",2,2.5,"c",3,3.75,"d",4,4.5),r==36);
    assert(!fclose(fp));
}
static void processes(void)
{
    int r,status; pid_t pid;
    char *const argv[]={"true",NULL}; char *const env[]={NULL};
    WALL("posix_spawn/true/wait",16,r=posix_spawn(&pid,"/bin/true",NULL,NULL,argv,env); assert(!r); assert(waitpid(pid,&status,0)==pid),WIFEXITED(status)&&!WEXITSTATUS(status));
    FILE *fp; int ch;
    WALL("popen/printf/read/wait",16,fp=popen("printf x","r"); assert(fp); ch=fgetc(fp); r=pclose(fp),ch=='x'&&!r);
}
static void synchronization(void)
{
    sem_t sem; int a,b; assert(!sem_init(&sem,0,1));
    RUN("sem/trywait-post/uncontended",8192,a=sem_trywait(&sem); b=sem_post(&sem),!a&&!b);
    RUN("sem/wait-post/uncontended",8192,a=sem_wait(&sem); b=sem_post(&sem),!a&&!b);
    assert(!sem_destroy(&sem));
    pthread_cond_t cond=PTHREAD_COND_INITIALIZER;
    RUN("cond/signal/no-waiters",8192,a=pthread_cond_signal(&cond),!a);
    RUN("cond/broadcast/no-waiters",8192,a=pthread_cond_broadcast(&cond),!a);
    assert(!pthread_cond_destroy(&cond));
}
static void wrappers(void)
{
    void *p; int r; long x; unsigned u=41; ssize_t n; unsigned char buf[16];
    RUN("mmap-munmap/anonymous/4096",256,p=mmap(NULL,4096,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0); assert(p!=MAP_FAILED); r=munmap(p,4096),!r);
    RUN("mmap/zero-length",2048,p=mmap(NULL,0,PROT_NONE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0),p==MAP_FAILED&&errno==EINVAL);
    RUN("munmap/unaligned",2048,r=munmap((void *)(uintptr_t)1,4096),r==-1&&errno==EINVAL);
    RUN("dlsym/static/miss",8192,p=dlsym(RTLD_DEFAULT,"velc_survey_no_such_symbol"),!p);
    RUN("random/seeded",8192,x=random(),x>=0);
    RUN("rand_r/seeded",8192,r=rand_r(&u),r>=0);
    RUN("getrandom/16",1024,n=getrandom(buf,sizeof buf,0),n==(ssize_t)sizeof buf);
    struct crypt_data state={0}; char *hash;
    RUN("crypt_r/des/fixture",64,hash=crypt_r("test-vector","ab",&state),hash&&strlen(hash)==13&&!strncmp(hash,"ab",2));
    RUN("crypt_r/md5/fixture",16,hash=crypt_r("test-vector","$1$salt$",&state),hash&&strlen(hash)==30&&!strncmp(hash,"$1$salt$",8));
}
int main(int argc,char **argv)
{
    timed=argc==2&&!strcmp(argv[1],"time");
    search_rows(); encode_streams(); names_and_formats(); processes(); synchronization(); wrappers();
}
