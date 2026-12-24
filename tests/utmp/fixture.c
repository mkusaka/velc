#include <stddef.h>
#include <errno.h>
#include <string.h>
#include <utmpx.h>
#include <utmp.h>

#ifdef __cplusplus
#define SA static_assert
#define ALIGN alignof
#else
#define SA _Static_assert
#define ALIGN _Alignof
#endif
#define MEMBER(name, offset, width) \
    SA(offsetof(struct utmpx,name)==(offset) && sizeof(((struct utmpx *)0)->name)==(width), #name)
SA(sizeof(struct utmpx)==400 && ALIGN(struct utmpx)==8,"utmpx");
SA(sizeof(struct utmp)==400 && ALIGN(struct utmp)==8,"utmp");
MEMBER(ut_type,0,2);
MEMBER(__ut_pad1,2,2);
MEMBER(ut_pid,4,4);
MEMBER(ut_line,8,32);
MEMBER(ut_id,40,4);
MEMBER(ut_user,44,32);
MEMBER(ut_host,76,256);
MEMBER(ut_exit.__e_termination,332,2);
MEMBER(ut_exit.__e_exit,334,2);
MEMBER(ut_session,336,4);
MEMBER(__ut_pad2,340,4);
MEMBER(ut_tv.tv_sec,344,8);
MEMBER(ut_tv.tv_usec,352,8);
MEMBER(ut_addr_v6,360,16);
MEMBER(__unused,376,20);
MEMBER(ut_time,344,8);
MEMBER(ut_name,44,32);
MEMBER(ut_addr,360,4);
SA(sizeof(struct lastlog)==296 && ALIGN(struct lastlog)==8,"lastlog");
SA(offsetof(struct lastlog,ll_time)==0 && offsetof(struct lastlog,ll_line)==8 &&
   offsetof(struct lastlog,ll_host)==40, "lastlog fields");
SA(UT_NAMESIZE==32 && UT_LINESIZE==32 && UT_HOSTSIZE==256,"legacy lengths");
SA(EMPTY==0 && RUN_LVL==1 && BOOT_TIME==2 && NEW_TIME==3 && OLD_TIME==4 &&
   INIT_PROCESS==5 && LOGIN_PROCESS==6 && USER_PROCESS==7 && DEAD_PROCESS==8 && ACCOUNTING==9,
   "record constants");

typedef void (*Void)(void);
typedef struct utmpx *(*Next)(void);
typedef struct utmpx *(*Record)(const struct utmpx *);
typedef void (*Update)(const char *, const struct utmpx *);
typedef int (*File)(const char *);
static Void volatile noargs[]={endutxent,endutent,setutxent,setutent};
static Next volatile next[]={getutxent,getutent};
static Record volatile recs[]={getutxid,getutid,getutxline,getutline,pututxline,pututline};
static Update volatile update[]={updwtmpx,updwtmp};
static File volatile files[]={utmpxname,utmpname};
int main(void)
{
    struct storage {
        unsigned char before[16];
        struct utmpx entry;
        unsigned char after[16];
        char label[64];
    } data, control;
    const int seeds[]={0, EINVAL, EBUSY, ENOTSUP};
    for (unsigned j=0;j<sizeof seeds/sizeof *seeds;++j) {
        memset(&data, (int)(0x5a+j), sizeof data);
        data.entry.ut_type = USER_PROCESS;
        data.entry.ut_pid = 123;
        memcpy(data.label, "synthetic-label-never-opened", sizeof "synthetic-label-never-opened");
        memcpy(&control,&data,sizeof data);
        for (unsigned i=0;i<sizeof noargs/sizeof *noargs;++i) {
            errno=seeds[j]; noargs[i]();
            if (errno!=seeds[j] || memcmp(&data,&control,sizeof data)) return 1;
        }
        for (unsigned i=0;i<sizeof next/sizeof *next;++i) {
            errno=seeds[j];
            if (next[i]() || errno!=seeds[j] || memcmp(&data,&control,sizeof data)) return 2;
        }
        for (unsigned i=0;i<sizeof recs/sizeof *recs;++i) {
            errno=seeds[j];
            if (recs[i](&data.entry) || errno!=seeds[j] || memcmp(&data,&control,sizeof data)) return 3;
        }
        for (unsigned i=0;i<sizeof update/sizeof *update;++i) {
            errno=seeds[j]; update[i](data.label,&data.entry);
            if (errno!=seeds[j] || memcmp(&data,&control,sizeof data)) return 4;
        }
        for (unsigned i=0;i<sizeof files/sizeof *files;++i) {
            errno=seeds[j];
            if (files[i](data.label)!=-1 || errno!=ENOTSUP ||
                memcmp(&data,&control,sizeof data)) return 5;
        }
    }
    if (noargs[0]!=noargs[1] || noargs[2]!=noargs[3] || noargs[0]==noargs[2] ||
        next[0]!=next[1] || update[0]!=update[1] || files[0]!=files[1]) return 6;
    for(unsigned i=0;i<6;++i)
        for(unsigned j=0;j<6;++j)
            if ((recs[i]==recs[j]) != (i/2==j/2)) return 7;
    return 0;
}
