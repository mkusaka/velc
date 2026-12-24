#ifndef VELC_PWD_H
#define VELC_PWD_H
#include <features.h>
#include <bits/types.h>
#include <stddef.h>
#ifdef _GNU_SOURCE
#include <stdio.h>
#endif
struct passwd {char *pw_name, *pw_passwd; uid_t pw_uid; gid_t pw_gid; char *pw_gecos, *pw_dir, *pw_shell;};
__VELC_BEGIN
#if defined(_XOPEN_SOURCE) || defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
struct passwd *getpwent(void);
void setpwent(void);
void endpwent(void);
#endif
#ifdef _GNU_SOURCE
struct passwd *fgetpwent(FILE *);
int putpwent(const struct passwd *, FILE *);
#endif
struct passwd *getpwnam(const char *);
struct passwd *getpwuid(uid_t);
#ifdef __VELC_POSIX
int getpwnam_r(const char *, struct passwd *, char *, size_t, struct passwd **);
int getpwuid_r(uid_t, struct passwd *, char *, size_t, struct passwd **);
#endif
__VELC_END
#endif
