#ifndef VELC_GRP_H
#define VELC_GRP_H
#include <features.h>
#include <bits/types.h>
#include <stddef.h>
#ifdef _GNU_SOURCE
#include <stdio.h>
#endif
struct group {char *gr_name, *gr_passwd; gid_t gr_gid; char **gr_mem;};
__VELC_BEGIN
#if defined(_XOPEN_SOURCE) || defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
struct group *getgrent(void);
void setgrent(void);
void endgrent(void);
#endif
#ifdef _GNU_SOURCE
struct group *fgetgrent(FILE *);
int putgrent(const struct group *, FILE *);
#endif
struct group *getgrnam(const char *);
struct group *getgrgid(gid_t);
#ifdef __VELC_EXT
int getgrouplist(const char *, gid_t, gid_t *, int *);
#endif
int setgroups(size_t, const gid_t *);
#ifdef __VELC_POSIX
int getgrnam_r(const char *, struct group *, char *, size_t, struct group **);
int getgrgid_r(gid_t, struct group *, char *, size_t, struct group **);
#endif
__VELC_END
#endif
