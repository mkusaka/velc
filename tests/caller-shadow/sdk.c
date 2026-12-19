#include <shadow.h>
#include <stddef.h>
struct spwd *(*get_synthetic)(FILE *)=fgetspent;
int (*put_synthetic)(const struct spwd *,FILE *)=putspent;
unsigned long layout[]={sizeof(struct spwd),__alignof__(struct spwd),offsetof(struct spwd,sp_namp),offsetof(struct spwd,sp_pwdp),offsetof(struct spwd,sp_lstchg),offsetof(struct spwd,sp_min),offsetof(struct spwd,sp_max),offsetof(struct spwd,sp_warn),offsetof(struct spwd,sp_inact),offsetof(struct spwd,sp_expire),offsetof(struct spwd,sp_flag)};
