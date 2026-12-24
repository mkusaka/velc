#ifndef VELC_SYS_SYSMACROS_H
#define VELC_SYS_SYSMACROS_H
/* Linux x86-64 64-bit dev_t split. Each of the split macros follows
   the traditional two-extraction macro interface. */
#define major(d) ((unsigned)((((d)>>31>>1)&0xfffff000U)|(((d)>>8)&0xfffU)))
#define minor(d) ((unsigned)((((d)>>12)&0xffffff00U)|((d)&0xffU)))
#define makedev(a,b) ((((a)&0xfffff000ULL)<<32)|(((a)&0xfffULL)<<8)|(((b)&0xffffff00ULL)<<12)|((b)&0xffULL))
#endif
