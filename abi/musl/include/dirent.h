#ifndef VELC_DIRENT_H
#define VELC_DIRENT_H
#include <features.h>
#include <bits/types.h>
typedef struct __dirstream DIR;
typedef unsigned short reclen_t;
struct posix_dent { ino_t d_ino; off_t d_off; reclen_t d_reclen; unsigned char d_type; char d_name[]; };
#define d_fileno d_ino
struct dirent {
    ino_t d_ino;
    off_t d_off;
    unsigned short d_reclen;
    unsigned char d_type;
    char d_name[256];
};

#define DT_UNKNOWN 0
#define DT_FIFO 1
#define DT_CHR 2
#define DT_DIR 4
#define DT_BLK 6
#define DT_REG 8
#define DT_LNK 10
#define DT_SOCK 12
#define DT_WHT 14
#ifdef __VELC_EXT
#define IFTODT(m) (((m) & 0170000) >> 12)
#define DTTOIF(d) ((d) << 12)
#endif
__VELC_BEGIN
DIR *opendir(const char *);
DIR *fdopendir(int);
struct dirent *readdir(DIR *);
int readdir_r(DIR *__restrict, struct dirent *__restrict, struct dirent **__restrict);
int closedir(DIR *);
int dirfd(DIR *);
void rewinddir(DIR *);
ssize_t posix_getdents(int, void *, size_t, int);
int alphasort(const struct dirent **, const struct dirent **);
int scandir(const char *, struct dirent ***, int (*)(const struct dirent *), int (*)(const struct dirent **, const struct dirent **));
#ifdef _GNU_SOURCE
int versionsort(const struct dirent **, const struct dirent **);
#endif
#ifdef _LARGEFILE64_SOURCE
#define dirent64 dirent
#define readdir64 readdir
#define readdir64_r readdir_r
#define scandir64 scandir
#define alphasort64 alphasort
#define versionsort64 versionsort
#define getdents64 getdents
#endif
#if defined(_XOPEN_SOURCE) || defined(__VELC_EXT)
long telldir(DIR *);
void seekdir(DIR *, long);
#endif
#ifdef __VELC_EXT
int getdents(int, struct dirent *, size_t);
#endif
__VELC_END
#endif
