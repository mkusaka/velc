#ifndef VELC_LIBINTL_H
#define VELC_LIBINTL_H
#include <features.h>
__VELC_BEGIN
char *gettext(const char *);
char *dgettext(const char *,const char *);
char *dcgettext(const char *,const char *,int);
char *ngettext(const char *,const char *,unsigned long);
char *dngettext(const char *,const char *,const char *,unsigned long);
char *dcngettext(const char *,const char *,const char *,unsigned long,int);
char *textdomain(const char *);
char *bindtextdomain(const char *,const char *);
char *bind_textdomain_codeset(const char *,const char *);
__VELC_END
#endif
