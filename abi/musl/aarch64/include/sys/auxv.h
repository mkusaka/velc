#ifndef VELC_SYS_AUXV_H
#define VELC_SYS_AUXV_H
#include <features.h>
#include <elf.h>
#include <bits/hwcap.h>
__VELC_BEGIN
unsigned long getauxval(unsigned long);
__VELC_END
#endif
