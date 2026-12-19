#ifndef VELC_SHADOW_H
#define VELC_SHADOW_H
#include <features.h>
#include <stdio.h>
#define SHADOW "/etc/shadow"
struct spwd {
 char *sp_namp, *sp_pwdp;
 long sp_lstchg, sp_min, sp_max, sp_warn, sp_inact, sp_expire;
 unsigned long sp_flag;
};
__VELC_BEGIN
struct spwd *fgetspent(FILE *);
int putspent(const struct spwd *, FILE *);
void setspent(void);
void endspent(void);
struct spwd *getspent(void);
int lckpwdf(void);
int ulckpwdf(void);
__VELC_END
#endif
