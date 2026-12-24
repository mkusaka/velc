#include <nl_types.h>
#include <langinfo.h>
#ifdef __cplusplus
#define A(cond) static_assert(cond,"catalog ABI")
#else
#define A(cond) _Static_assert(cond,"catalog ABI")
#endif
A(sizeof(nl_catd)==8 && sizeof(nl_item)==4 && NL_SETD==1 && NL_CAT_LOCALE==1);
nl_catd (*catalog_open)(const char *,int)=catopen;
char *(*catalog_get)(nl_catd,int,int,const char *)=catgets;
int (*catalog_close)(nl_catd)=catclose;
