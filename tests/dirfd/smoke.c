#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <unistd.h>

_Static_assert(sizeof(struct dirent)==280 && _Alignof(struct dirent)==8, "dirent ABI");
_Static_assert(offsetof(struct dirent,d_ino)==0 && offsetof(struct dirent,d_off)==8 &&
    offsetof(struct dirent,d_reclen)==16 && offsetof(struct dirent,d_type)==18 &&
    offsetof(struct dirent,d_name)==19, "dirent native field offsets");
_Static_assert(sizeof(struct winsize)==8 && offsetof(struct stat,st_mode)==24 &&
    sizeof(struct stat)==144, "winsize/stat ABI");
_Static_assert(sizeof(uid_t)==4 && sizeof(gid_t)==4 && sizeof(pid_t)==4, "id ABI");
typedef int (*ioctl_type)(int,int,...);
_Static_assert(__builtin_types_compatible_p(__typeof__(&ioctl),ioctl_type), "ioctl request int");

static int descriptor_ops(void) {
    int fds[2], count;
    if (pipe(fds)) return 70;
    errno=145;
    if (isatty(fds[0])!=0 || errno!=ENOTTY || isatty(-1)!=0 || errno!=EBADF) return 71;
    if (write(fds[1],"xyz",3)!=3 || ioctl(fds[0],FIONREAD,&count) || count!=3 ||
        ioctl(-1,FIONREAD,&count)!=-1 || errno!=EBADF) return 72;
    const int tty=open("/dev/ptmx",O_RDWR|O_NOCTTY|O_CLOEXEC);
    if (tty>=0) {
        struct winsize ws;
        if (!isatty(tty) || ioctl(tty,TIOCGWINSZ,&ws) || close(tty)) return 73;
    }
    errno=142;
    if (dup3(fds[0],63,O_CLOEXEC)!=63 || !(fcntl(63,F_GETFD)&FD_CLOEXEC) ||
        dup3(63,63,0)!=-1 || errno!=EINVAL ||
        dup3(63,64,0)!=64 || (fcntl(64,F_GETFD)&FD_CLOEXEC)) return 74;
    char three[3];
    if (read(64,three,sizeof three)!=3 || memcmp(three,"xyz",3) ||
        dup3(fds[0],65,1)!=-1 || errno!=EINVAL ||
        close(63)||close(64)||close(fds[0])||close(fds[1])) return 75;
    const pid_t p=getpid(), g=getpgrp();
    if (getpgid(0)!=g || getpgid(p)!=g || getsid(0)<=0 ||
        getpgid(-1)!=-1 || errno!=ESRCH) return 76;
    if ((long)getuid()!=syscall(102L) || (long)getgid()!=syscall(104L) ||
        (long)geteuid()!=syscall(107L) || (long)getegid()!=syscall(108L)) return 77;
    if (setpgid(-1,-1)!=-1 || errno!=EINVAL) return 78;
    if (p!=g && (setsid()!=p || getpgrp()!=p || getsid(p)!=p)) return 79;
    return 0;
}

static int create_files(int fd) {
    for (int i=0;i<151;i++) {
        char s[]="e000";
        s[1]=(char)('0'+(i/100)%10);
        s[2]=(char)('0'+(i/10)%10);
        s[3]=(char)('0'+i%10);
        int f=openat(fd,s,O_CREAT|O_EXCL|O_WRONLY,0600);
        if (f<0 || close(f)) return 80;
    }
    char maxname[256];
    memset(maxname,'L',255); maxname[255]=0;
    int f=openat(fd,maxname,O_CREAT|O_EXCL|O_WRONLY,0600);
    if (f<0 || close(f)) return 81;
    if (mkfifo("d/p0",0600) || mkfifoat(fd,"p1",0600) ||
        fchmodat(fd,"p1",0644,0)) return 82;
    f=openat(fd,"e003",O_PATH);
    if (f<0 || fchmod(f,0640) || close(f)) return 83;
    struct stat st;
    if (fstatat(fd,"p1",&st,0) || !S_ISFIFO(st.st_mode) || (st.st_mode&0777)!=0644 ||
        fstatat(fd,"e003",&st,0) || (st.st_mode&0777)!=0640) return 84;
    if (symlinkat("e003",fd,"s") ||
        fchmodat(fd,"s",0600,AT_SYMLINK_NOFOLLOW)!=-1 ||
        (errno!=EOPNOTSUPP && errno!=ENOTSUP) ||
        fstatat(fd,"e003",&st,0) || (st.st_mode&0777)!=0640) return 85;
    return 0;
}

static int directory_ops(const char *root) {
    if (chdir(root) || mkdir("d",0700)) return 86;
    int fd=open("d",O_DIRECTORY|O_RDONLY);
    if (fd<0) return 87;
    int r=create_files(fd);
    if (r) return r;
    DIR *d=fdopendir(fd);
    if (!d || dirfd(d)!=fd || !(fcntl(fd,F_GETFD)&FD_CLOEXEC) || telldir(d)!=0) return 88;
    struct dirent *e=readdir(d);
    if (!e || !e->d_name[0]) return 89;
    long cookie=telldir(d);
    e=readdir(d);
    if (!e || !e->d_name[0]) return 90;
    char second[256];
    strcpy(second,e->d_name);
    seekdir(d,cookie);
    e=readdir(d);
    if (!e || strcmp(e->d_name,second)) return 91;
    rewinddir(d);
    if (telldir(d)!=0) return 92;
    int total=0, small=0, long_name=0, types=0;
    errno=143;
    while ((e=readdir(d))) {
        total++;
        if (e->d_reclen<24 || e->d_reclen>280 || e->d_reclen%8 || e->d_off!=telldir(d)) return 93;
        if (e->d_name[0]=='e') { if (strlen(e->d_name)!=4) return 94; small++; }
        if (e->d_name[0]=='L') { if (strlen(e->d_name)!=255 || e->d_reclen!=280) return 95; long_name++; }
        if (e->d_name[0]=='p' && e->d_type==DT_FIFO) types++;
        if (e->d_name[0]=='s' && e->d_type==DT_LNK) types++;
    }
    if (total!=157 || small!=151 || long_name!=1 || types!=3 || errno!=143 ||
        readdir(d)!=NULL || errno!=143 || closedir(d) || fcntl(fd,F_GETFD)!=-1 || errno!=EBADF) return 96;
    d=opendir("d");
    if (!d || !(fcntl(dirfd(d),F_GETFD)&FD_CLOEXEC)) return 97;
    struct dirent item,*result=NULL;
    errno=144;
    if (readdir_r(d,&item,&result) || result!=&item || errno!=144 || closedir(d)) return 98;
    fd=open("d/e000",O_RDONLY);
    if (fd<0 || fdopendir(fd)!=NULL || errno!=ENOTDIR || close(fd) ||
        opendir("missing")!=NULL || errno!=ENOENT || opendir("d/e000")!=NULL || errno!=ENOTDIR) return 99;
    fd=open("d",O_PATH);
    if (fd<0 || fdopendir(fd)!=NULL || errno!=EBADF || close(fd)) return 100;
    fd=open("d",O_DIRECTORY|O_RDONLY);
    _Alignas(8) unsigned char batch[512];
    if (fd<0 || getdents(fd,(struct dirent *)batch,sizeof batch)<=0 || close(fd)
        || getdents(-1,(struct dirent *)batch,sizeof batch)!=-1 || errno!=EBADF) return 101;
    return 0;
}

int main(int argc,char **argv) {
    if (argc!=2) return 69;
    int r=descriptor_ops();
    if (r) return r;
    r=directory_ops(argv[1]);
    if (r) return r;
    static const char ok[]="directory streams, descriptors, process IDs and file modes passed\n";
    if(write(1,ok,sizeof ok-1)!=(ssize_t)(sizeof ok-1)) return 102;
    return 28;
}
