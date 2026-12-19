#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

_Static_assert(sizeof(struct timespec) == 16 && _Alignof(struct timespec) == 8, "timespec");
_Static_assert(offsetof(struct timespec,tv_nsec) == 8, "timespec ns");
_Static_assert(sizeof(struct timeval) == 16 && offsetof(struct timeval,tv_usec) == 8, "timeval");
_Static_assert(sizeof(struct stat) == 144 && _Alignof(struct stat) == 8, "stat");
_Static_assert(offsetof(struct stat,st_nlink) == 16 && offsetof(struct stat,st_mode) == 24, "stat types");
_Static_assert(offsetof(struct stat,st_rdev) == 40 && offsetof(struct stat,st_size) == 48, "stat dev size");
_Static_assert(offsetof(struct stat,st_atim) == 72 && offsetof(struct stat,st_ctim) == 104, "stat time fields");

int main(int argc, char **argv) {
    if (argc != 2 || chdir(argv[1])) return 70;
    const mode_t old_mask = umask(0027);
    if (mkdir("tree", 0777) || access("tree", F_OK) || umask(old_mask) != 0027) return 71;
    struct stat s = {0}, d = {0}, l = {0};
    if (stat("tree", &s) || !S_ISDIR(s.st_mode) || (s.st_mode & 0777) != 0750) return 72;
    const int dir = open("tree", O_RDONLY | O_DIRECTORY);
    if (dir < 0 || mkdirat(dir, "nested", 0700)) return 73;
    const int fd = openat(dir, "file", O_CREAT | O_WRONLY | O_EXCL, 0600);
    if (fd < 0 || ftruncate(fd, 8) || fstat(fd, &s) || !S_ISREG(s.st_mode) || s.st_size != 8) return 74;
    const struct timespec stamps[2] = {{1700001234,1234000},{1700002345,3456000}};
    if (utimensat(dir, "file", stamps, 0) || truncate("tree/file", 4) || chmod("tree/file", 0640)) return 75;
    /* Truncate can reset mtime; set explicit timestamps again. */
    if (utimensat(dir, "file", stamps, 0) || fstatat(dir, "file", &d, 0) ||
        d.st_ino != s.st_ino || d.st_dev != s.st_dev || d.st_size != 4 || (d.st_mode & 0777) != 0640 ||
        d.st_atim.tv_sec != stamps[0].tv_sec || d.st_atim.tv_nsec != stamps[0].tv_nsec ||
        d.st_mtim.tv_sec != stamps[1].tv_sec || d.st_mtim.tv_nsec != stamps[1].tv_nsec) return 76;
    if (link("tree/file","tree/hard") || linkat(dir,"file",dir,"hard2",0) ||
        fstat(fd,&s) || s.st_nlink != 3 ||
        symlink("file","tree/soft") || symlinkat("file",dir,"soft2") ||
        lstat("tree/soft",&l) || !S_ISLNK(l.st_mode) ||
        fstatat(dir,"soft2",&l,AT_SYMLINK_NOFOLLOW) || !S_ISLNK(l.st_mode) ||
        fstatat(dir,"soft2",&l,0) || l.st_ino != s.st_ino ||
        fstatat(fd,"",&l,AT_EMPTY_PATH) || l.st_ino != s.st_ino) return 77;
    const int path_fd = open("tree/file", O_PATH);
    if (path_fd < 0 || fstat(path_fd, &l) || l.st_ino != s.st_ino || close(path_fd)) return 78;
    char buf[7] = {'?','?','?','?','?','?','?'};
    errno = 141;
    if (readlink("tree/soft",buf,3) != 3 || buf[0]!='f' || buf[1]!='i' || buf[2]!='l' || buf[3]!='?' ||
        errno != 141 || readlinkat(dir,"soft2",buf,7) != 4 || buf[3]!='e' || buf[4]!='?' ||
        readlink("tree/soft",NULL,0) != 0 || readlinkat(dir,"soft2",NULL,0) != 0 ||
        readlink("tree/file",NULL,0) != -1 || errno != EINVAL) return 79;
    if (renameat(dir,"hard2",dir,"moved") || rename("tree/hard","tree/mapped") ||
        unlinkat(dir,"moved",0) || unlinkat(dir,"mapped",0) || unlinkat(dir,"soft2",0) ||
        unlinkat(dir,"soft",0) || close(fd) || unlinkat(dir,"file",0) || close(dir) ||
        rmdir("tree/nested") || rmdir("tree")) return 80;
    s.st_size = 444;
    if (stat("nothing",&s) != -1 || errno != ENOENT || s.st_size != 444 ||
        fstat(-1,&s) != -1 || errno != EBADF || s.st_size != 444) return 81;
    struct timespec now = {0}, res = {0};
    struct timeval wall = {0};
    errno = 146;
    if (clock_gettime(CLOCK_REALTIME,&now) || now.tv_sec < 946684800 || now.tv_nsec < 0 ||
        now.tv_nsec >= 1000000000 || clock_getres(CLOCK_MONOTONIC,&res) ||
        res.tv_sec != 0 || res.tv_nsec <= 0 || clock_getres(CLOCK_MONOTONIC,NULL) ||
        gettimeofday(&wall,NULL) || wall.tv_sec < 946684800 || wall.tv_usec < 0 || wall.tv_usec >= 1000000 ||
        gettimeofday(NULL,NULL) || errno != 146) return 82;
    time_t t = 0;
    const time_t tr = time(&t);
    if (tr != t || t < 946684800 || errno != 146) return 83;
    struct timespec zero = {0,0}, invalid = {0,1000000000L};
    if (nanosleep(&zero,NULL) || clock_nanosleep(CLOCK_MONOTONIC,0,&zero,NULL) ||
        clock_nanosleep(CLOCK_THREAD_CPUTIME_ID,0,&zero,NULL) != EINVAL || errno != 146 ||
        clock_gettime(-77,&now) != -1 || errno != EINVAL) return 84;
    errno = 147;
    if (clock_nanosleep(CLOCK_MONOTONIC,0,&invalid,NULL) != EINVAL || errno != 147 ||
        nanosleep(&invalid,NULL) != -1 || errno != EINVAL) return 85;
    static const char ok[] = "POSIX filesystem/time invariants passed\n";
    if (write(1,ok,sizeof ok-1) != (ssize_t)(sizeof ok-1)) return 86;
    return 26;
}
