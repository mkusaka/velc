/* Linker --wrap fault injection into the actual static CRT entry path. */
typedef __UINTPTR_TYPE__ word;
extern void __real___velc_start(word *);

void __wrap___velc_start(word *stack) {
    word *aux = stack + stack[0] + 2;
    while (*aux) ++aux; /* Skip envp. */
    ++aux;
#if BAD_TAG == 0
    /* Replace a nonessential tag and AT_SECURE, in physical vector order. */
    int changed = 0;
    for (; aux[0]; aux += 2) {
        if (aux[0] != 6 && aux[0] != 23) continue;
        aux[0] = 23;
        aux[1] = changed++ == 0 ? BAD_VALUE : 0;
    }
    if (changed != 2) __builtin_trap();
#else
    while (aux[0] && aux[0] != BAD_TAG) aux += 2;
    if (aux[0] == BAD_TAG) aux[1] = BAD_VALUE;
#endif
    __real___velc_start(stack);
}

extern int issetugid(void);
/* A malformed start does not get here. A program with raised rights has to know it. */
int main(void) { return issetugid() ? 98 : 99; }
