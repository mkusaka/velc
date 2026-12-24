#include <mntent.h>
#include <stddef.h>
#ifdef __cplusplus
#define A(cond) static_assert(cond,"mntent ABI")
#else
#define A(cond) _Static_assert(cond,"mntent ABI")
#endif
A(sizeof(struct mntent)==40 && offsetof(struct mntent,mnt_dir)==8 &&
 offsetof(struct mntent,mnt_freq)==32 && offsetof(struct mntent,mnt_passno)==36);
FILE *(*mount_open)(const char *,const char *)=setmntent;
int (*mount_close)(FILE *)=endmntent;
struct mntent *(*mount_get)(FILE *)=getmntent;
struct mntent *(*mount_get_r)(FILE *,struct mntent *,char *,int)=getmntent_r;
int (*mount_add)(FILE *,const struct mntent *)=addmntent;
char *(*mount_option)(const struct mntent *,const char *)=hasmntopt;
