#ifndef VELC_SYS_USER_H
#define VELC_SYS_USER_H
#include <limits.h>
#include <stdint.h>
#include <unistd.h>
#undef __WORDSIZE
#define __WORDSIZE 64
#include <bits/user.h>
#endif
