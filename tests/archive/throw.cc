// Throws and catches in main and in another thread. No header, so any C library does.
extern "C" {
int pthread_create(unsigned long *, const void *, void *(*)(void *), void *);
int pthread_join(unsigned long, void **);
long write(int, const void *, unsigned long);
// The libraries of a GCC for glibc want these. The unwinder finds the frames by what crtbeginT.o registers.
int _dl_find_object(void *, void *) { return -1; }
unsigned long strtoul(const char *, char **, int);
unsigned long __isoc23_strtoul(const char *s, char **end, int base) { return strtoul(s, end, base); }
int vsprintf(char *, const char *, __builtin_va_list);
int __sprintf_chk(char *out, int, unsigned long, const char *format, ...)
{
	__builtin_va_list list;
	__builtin_va_start(list, format);
	int n = vsprintf(out, format, list);
	__builtin_va_end(list);
	return n;
}
extern char __libc_single_threaded;
char __libc_single_threaded = 0;
}

struct Guard {
	const char *text;
	~Guard() { write(1, text, 1); }
};

__attribute__((noinline)) static void thrower(int n)
{
	Guard guard{"g"};
	if (n)
		thrower(n - 1);
	else
		throw 7;
	__asm__("");
}

static void *run(void *)
{
	try {
		thrower(3);
	} catch (int n) {
		write(1, n == 7 ? "caught\n" : "wrong\n", n == 7 ? 7 : 6);
	}
	return nullptr;
}

int main()
{
	unsigned long thread;
	run(nullptr);
	if (pthread_create(&thread, nullptr, run, nullptr) || pthread_join(thread, nullptr))
		return 1;
	return 0;
}
