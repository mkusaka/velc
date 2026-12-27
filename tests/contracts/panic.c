/* The panic handler of the checks: libcore calls it by the name that run.py gives it. */
long write(int, const void *, unsigned long);
void _exit(int) __attribute__((noreturn));
void velc_pbt_panic(void)
{
    static const char text[] = "a check or the code under it panicked\n";
    write(1, text, sizeof text - 1);
    _exit(101);
}
void rust_eh_personality(void) {}
