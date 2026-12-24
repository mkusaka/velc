#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/random.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

_Static_assert(sizeof(mode_t)==4 && O_ACCMODE==(3|O_PATH) && O_EXCL==128 && O_CREAT==64 &&
               O_PATH==0x200000 && SYS_getrandom==318, "native tempfile ABI");

extern int __real_open(const char *,int,...);
extern int __real_mkdir(const char *,mode_t);
static int track_open,track_mkdir,open_calls,mkdir_calls,inject_error,inject_left,reject_shape;
static int wanted_flags;
static int allowed(char c) { return ('A'<=c&&c<='P')||('a'<=c&&c<='p'); }
static int template_shape(const char *name,const char *left,const char *right) {
    const size_t l=strlen(left);
    if(strncmp(name,left,l)||strlen(name)!=l+6+strlen(right)||strcmp(name+l+6,right)) return 0;
    for(size_t i=0;i<6;i++) if(!allowed(name[l+i])) return 0;
    return 1;
}
int __wrap_open(const char *path,int flags,...) {
    va_list args;
    mode_t mode=0;
    if((flags&O_CREAT)||((flags&O_TMPFILE)==O_TMPFILE)) {
        va_start(args,flags);
        mode=va_arg(args,mode_t);
        va_end(args);
    }
    if(track_open) {
        ++open_calls;
        if((flags&(O_CREAT|O_EXCL|O_ACCMODE))!=(O_CREAT|O_EXCL|O_RDWR)||
            (flags&wanted_flags)!=wanted_flags||mode!=0600) reject_shape=1;
        if(inject_left>0) { --inject_left; errno=inject_error; return -1; }
    }
    return __real_open(path,flags,mode);
}
int __wrap_mkdir(const char *path,mode_t mode) {
    if(track_mkdir) {
        ++mkdir_calls;
        if(mode!=0700) reject_shape=1;
        if(inject_left>0) { --inject_left; errno=inject_error; return -1; }
    }
    return __real_mkdir(path,mode);
}

static int entropy_positive(void) {
    unsigned char a[258],b[32];
    memset(a,0xa5,sizeof a);
    errno=131;
    if(getentropy(NULL,0)||errno!=131||
       getentropy(a+1,256)||a[0]!=0xa5||a[257]!=0xa5||
       getrandom(b,sizeof b,0)!=(ssize_t)sizeof b||
       !memcmp(a+1,b,sizeof b)) return 70;
    if(getentropy(a+1,257)!=-1||errno!=EIO||a[257]!=0xa5||
       getrandom(b,sizeof b,0x80000000u)!=-1||errno!=EINVAL) return 71;
    return 0;
}
static int same_modes(int fd,mode_t perm) {
    struct stat s;
    return fstat(fd,&s)==0 && S_ISREG(s.st_mode) && (s.st_mode&0777)==perm;
}

static int temp_positive(void) {
    const mode_t old=umask(0);
    char a[]="plain-XXXXXX";
    track_open=1; open_calls=0;
    int fd=mkstemp(a);
    track_open=0;
    if(fd<0||open_calls!=1||reject_shape||!template_shape(a,"plain-","")||!same_modes(fd,0600)||
       (fcntl(fd,F_GETFL)&O_ACCMODE)!=O_RDWR||
       write(fd,"a",1)!=1||close(fd)||unlink(a)) return 72;
    char b[]="flags-XXXXXX";
    wanted_flags=O_CLOEXEC|O_APPEND;
    track_open=1;open_calls=0;
    fd=mkostemp(b,O_PATH|wanted_flags);
    track_open=0;
    if(fd<0||open_calls!=1||reject_shape||!(fcntl(fd,F_GETFD)&FD_CLOEXEC)||
       (fcntl(fd,F_GETFL)&(O_APPEND|O_ACCMODE))!=(O_APPEND|O_RDWR)||
       !template_shape(b,"flags-","")||!same_modes(fd,0600)||close(fd)||unlink(b)) return 73;
    char c[]="suffix-XXXXXX.tar.gz";
    wanted_flags=0; track_open=1;open_calls=0;
    fd=mkstemps(c,7);
    track_open=0;
    if(fd<0||open_calls!=1||reject_shape||!template_shape(c,"suffix-",".tar.gz")||close(fd)||unlink(c))
        return 74;
    char d[]="retry-XXXXXX.bin";
    wanted_flags=O_CLOEXEC;track_open=1;open_calls=0;inject_error=EEXIST;inject_left=3;
    fd=mkostemps(d,4,wanted_flags);
    track_open=0;
    if(fd<0||open_calls!=4||inject_left||reject_shape||!template_shape(d,"retry-",".bin")||
       !(fcntl(fd,F_GETFD)&FD_CLOEXEC)||close(fd)||unlink(d)) return 75;
    char dir[]="dir-XXXXXX";
    track_mkdir=1;mkdir_calls=0;inject_error=EEXIST;inject_left=2;
    char *p=mkdtemp(dir);
    track_mkdir=0;
    struct stat s;
    if(p!=dir||mkdir_calls!=3||inject_left||reject_shape||!template_shape(dir,"dir-","")||
       stat(dir,&s)||!S_ISDIR(s.st_mode)||(s.st_mode&0777)!=0700||rmdir(dir)) return 76;
    umask(old);
    return 0;
}
static int temp_failures(void) {
    char f[]="none-XXXXXX.sfx",d[]="notdir-XXXXXX",s[]="short",wrong[]="bad-XXXXXY",guard[]="mis-XXXXXX.end";
    wanted_flags=0;track_open=1;open_calls=0;inject_error=EEXIST;inject_left=100;
    int rc=mkstemps(f,4);
    track_open=0;
    if(rc!=-1||errno!=EEXIST||open_calls!=100||inject_left||reject_shape||strcmp(f,"none-XXXXXX.sfx")) return 77;
    track_mkdir=1;mkdir_calls=0;inject_error=EEXIST;inject_left=100;
    char *p=mkdtemp(d);
    track_mkdir=0;
    if(p||errno!=EEXIST||mkdir_calls!=100||inject_left||reject_shape||strcmp(d,"notdir-XXXXXX")) return 78;
    track_open=1;open_calls=0;inject_error=EACCES;inject_left=2;
    rc=mkstemp(d);
    track_open=0;inject_left=0;
    if(rc!=-1||errno!=EACCES||open_calls!=1||strcmp(d,"notdir-XXXXXX")) return 79;
    track_open=1;open_calls=0;
    if(mkstemp(s)!=-1||errno!=EINVAL||strcmp(s,"short")||
       mkstemp(wrong)!=-1||errno!=EINVAL||strcmp(wrong,"bad-XXXXXY")||
       mkstemps(guard,-1)!=-1||errno!=EINVAL||strcmp(guard,"mis-XXXXXX.end")||
       mkostemps(guard,500,0)!=-1||errno!=EINVAL||strcmp(guard,"mis-XXXXXX.end")||
       open_calls!=0) return 80;
    track_open=0;
    char missing[]="missing/parent-XXXXXX";
    if(mkstemp(missing)!=-1||errno!=ENOENT||strcmp(missing,"missing/parent-XXXXXX")) return 81;
    return 0;
}

static int guard_buffer(void) {
    char *area=mmap(NULL,8192,PROT_READ|PROT_WRITE,MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(area==MAP_FAILED||mprotect(area+4096,4096,PROT_NONE)) return 82;
    static const char base[]="guard-XXXXXX.sfx";
    char *p=area+4096-sizeof base;
    memcpy(p,base,sizeof base);
    int fd=mkstemps(p,4);
    if(fd<0||!template_shape(p,"guard-",".sfx")||close(fd)||unlink(p)||munmap(area,8192)) return 83;
    return 0;
}

/* A subprocess-only syscall result control. No external FS race or global
 * configuration: give this process ENOSYS only for native getrandom. */
struct insn {uint16_t code;uint8_t yes,no;uint32_t k;};
struct prog {uint16_t len;const struct insn *code;};
static int deny_entropy(void) {
    static const struct insn filter[]={
        {0x20,0,0,0}, {0x15,0,1,SYS_getrandom},
        {0x06,0,0,0x00050000u|ENOSYS}, {0x06,0,0,0x7fff0000u}
    };
    const struct prog program={(uint16_t)(sizeof filter/sizeof filter[0]),filter};
    if(syscall(SYS_prctl,38L,1L,0L,0L,0L)!=0 || syscall(SYS_seccomp,1L,0L,&program)!=0) return 84;
    return 0;
}
static int entropy_denied(int velc) {
    char name[]="denied-XXXXXX";
    unsigned char b[8];
    memset(b,0xa5,sizeof b);
    const int r=deny_entropy();
    if(r) return r;
    if(getentropy(b,sizeof b)!=-1||errno!=ENOSYS||b[0]!=0xa5||
       getrandom(b,sizeof b,0)!=-1||errno!=ENOSYS||b[7]!=0xa5) return 85;
    if(velc) {
        track_open=track_mkdir=1;open_calls=mkdir_calls=0;
        if(mkstemp(name)!=-1||errno!=ENOSYS||strcmp(name,"denied-XXXXXX")||open_calls||
            mkdtemp(name)||errno!=ENOSYS||strcmp(name,"denied-XXXXXX")||mkdir_calls) return 86;
    }
    static const char ok[]="kernel entropy denied without fallback\n";
    if(write(1,ok,sizeof ok-1)!=(ssize_t)(sizeof ok-1)) return 87;
    return 34;
}
static int bad_flags(void) {
    char name[]="unsafe-XXXXXX";
    track_open=1;open_calls=0;
    if(mkostemp(name,O_TMPFILE)!=-1||errno!=EINVAL||strcmp(name,"unsafe-XXXXXX")||open_calls) return 88;
    static const char ok[]="named-creation bypass flags rejected before open\n";
    if(write(1,ok,sizeof ok-1)!=(ssize_t)(sizeof ok-1)) return 89;
    return 35;
}
int main(int argc,char **argv) {
    if(argc!=3||chdir(argv[1])) return 69;
    if(argv[2][0]=='m'||argv[2][0]=='v') return entropy_denied(argv[2][0]=='v');
    if(argv[2][0]=='f') return bad_flags();
    int r=entropy_positive();if(r) return r;
    r=temp_positive();if(r) return r;
    r=temp_failures();if(r) return r;
    r=guard_buffer();if(r) return r;
    static const char ok[]="entropy, atomic flags, modes, suffix, collision retry and guard matched\n";
    if(write(1,ok,sizeof ok-1)!=(ssize_t)(sizeof ok-1)) return 90;
    return 33;
}
