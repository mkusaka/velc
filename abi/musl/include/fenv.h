#ifndef VELC_FENV_H
#define VELC_FENV_H
#ifdef __cplusplus
extern "C" {
#endif
#define FE_INVALID (1 << 0)
#define __FE_DENORM (1 << 1)
#define FE_DIVBYZERO (1 << 2)
#define FE_OVERFLOW (1 << 3)
#define FE_UNDERFLOW (1 << 4)
#define FE_INEXACT (1 << 5)
#define FE_ALL_EXCEPT 0x3f
#define FE_TONEAREST (0 << 10)
#define FE_DOWNWARD (1 << 10)
#define FE_UPWARD (2 << 10)
#define FE_TOWARDZERO (3 << 10)
typedef unsigned short fexcept_t;
typedef struct {
    unsigned short __control_word, __unused1, __status_word, __unused2, __tags, __unused3;
    unsigned int __eip;
    unsigned short __cs_selector;
    unsigned int __opcode:11, __unused4:5;
    unsigned int __data_offset;
    unsigned short __data_selector, __unused5;
    unsigned int __mxcsr;
} fenv_t;
#define FE_DFL_ENV ((const fenv_t *) -1)
int feclearexcept(int);
int fegetexceptflag(fexcept_t *, int);
int feraiseexcept(int);
int fesetexceptflag(const fexcept_t *, int);
int fetestexcept(int);
int fegetround(void);
int fesetround(int);
int fegetenv(fenv_t *);
int feholdexcept(fenv_t *);
int fesetenv(const fenv_t *);
int feupdateenv(const fenv_t *);
#ifdef __cplusplus
}
#endif
#endif
