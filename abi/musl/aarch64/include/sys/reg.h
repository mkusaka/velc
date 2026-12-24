#ifndef VELC_SYS_REG_H
#define VELC_SYS_REG_H
#include <limits.h>
#include <unistd.h>
/* AArch64 has no register index names. */
#undef __WORDSIZE
#define __WORDSIZE 64
#endif
