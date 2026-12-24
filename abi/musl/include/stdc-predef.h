#ifndef _STDC_PREDEF_H
#define _STDC_PREDEF_H
/* wchar_t and char32_t hold ISO 10646 code points; 2012-06 is the amendment. */
#define __STDC_ISO_10646__ 201206L
/* A compiler that defines __GCC_IEC_559 states whether its math conforms. */
#if !defined(__GCC_IEC_559) || __GCC_IEC_559 > 0
#define __STDC_IEC_559__ 1
#endif
#ifndef __STDC_UTF_16__
#define __STDC_UTF_16__ 1
#endif
#ifndef __STDC_UTF_32__
#define __STDC_UTF_32__ 1
#endif
#endif
