"""Programs for run.py. A case builds files and returns its (argv, env) runs.
A run with a third item is for velc alone and says what it prints: musl's
answer there depends on the memory next to its own.
"""
import os
import platform
import shutil
import struct

X86 = platform.machine() == "x86_64"
# The option for calls of __tls_get_addr, and the one for descriptors.
TRADITIONAL = "-mtls-dialect=" + ("gnu" if X86 else "trad")
DESCRIPTORS = "-mtls-dialect=" + ("gnu2" if X86 else "desc")
WHO = 'const char *who(void) { return "%s"; }'
ASK = 'const char *who(void); int main(void) { say("%s", who()); return 0; }'


def case_search_order(b):
    for place in ("env1", "env2", "rpath", "sys/lib", "sys/other"):
        b.so(f"{place}/libw.so", WHO % place)
    (b.root / "sys/etc").mkdir()
    (b.root / f"sys/etc/ld-musl-{platform.machine()}.path").write_text(f"{b.root}/none\n{b.root}/sys/other:{b.root}/sys/lib\n")
    b.exe(ASK, "-Wl,-rpath," + str(b.root / "rpath"), libs=["rpath/libw.so"])
    b.exe(ASK, name="plain", libs=["rpath/libw.so"])
    nested = ["ROOT/sys/lib/ld.so"]
    return [(["./main"], {}), (["./main"], {"LD_LIBRARY_PATH": "ROOT/env2:ROOT/env1"}),
            (["./main"], {"LD_LIBRARY_PATH": "::ROOT/none:\nROOT/env1:"}),
            (["./main"], {"LD_LIBRARY_PATH": "env2"}), (["./plain"], {}),
            ([*nested, "./plain"], {}), ([*nested, "./main"], {}),
            ([*nested, "--library-path", "ROOT/env1", "./main"], {}),
            ([*nested, "--library-path=ROOT/env2", "--", "./main"], {"LD_LIBRARY_PATH": "ROOT/env1"}),
            (["./main"], {"LD_LIBRARY_PATH": "ROOT/main"}), (["./main"], {"LD_LIBRARY_PATH": "/" + "x" * 600}),
            # The file with the search list gets the descriptor zero.
            (["/bin/sh", "-c", "exec ROOT/sys/lib/ld.so ./plain <&-"], {})]


def case_origin(b):
    b.so("bin/lib/deep/libleaf.so", WHO % "leaf")
    # The leaf is found through the search path of the program, not of libmid.
    b.so("bin/lib/libmid.so", 'const char *who(void); const char *mid(void) { return who(); }',
         libs=["bin/lib/deep/libleaf.so"])
    code = 'const char *mid(void); int main(void) { say("%s", mid()); return 0; }'
    both = "-Wl,-rpath,$ORIGIN/lib:${ORIGIN}/lib/deep,--allow-shlib-undefined"
    b.exe(code, both, name="bin/main", libs=["bin/lib/libmid.so"])
    b.exe(code, both, "-Wl,--disable-new-dtags", name="bin/old", libs=["bin/lib/libmid.so"])
    b.exe(code, "-Wl,-rpath,$ORIGIN/lib:$PLATFORM,--allow-shlib-undefined", name="bin/bad", libs=["bin/lib/libmid.so"])
    (b.root / "link").symlink_to("bin/main")
    return [(["bin/main"], {}), (["ROOT/bin/main"], {}), (["bin/old"], {}), (["./link"], {}), (["bin/bad"], {}),
            (["./interpreter", "bin/main"], {}), (["./interpreter", "ROOT/bin/main"], {})]


def case_startup_errors(b):
    b.so("libgone.so", "int gone(void) { return 1; }")
    b.so("libfew.so", "int kept(void) { return 1; } int dropped1(void) { return 1; } int dropped2; "
         "__attribute__((weak)) int soft(void) { return 1; }")
    b.exe("int gone(void), kept(void), dropped1(void); extern int dropped2; int main(void) "
          "{ return gone() + kept() + dropped1() + dropped2; }", "-Wl,-rpath,$ORIGIN", libs=["libgone.so", "libfew.so"])
    b.exe("int kept(void), dropped1(void); extern int dropped2; int main(void) "
          "{ return kept() + dropped1() + dropped2; }", "-Wl,-rpath,$ORIGIN", name="symbols", libs=["libfew.so"])
    b.so("libfew.so", "int kept(void) { return 1; }")
    (b.root / "libgone.so").unlink()
    (b.root / "dir").mkdir()
    (b.root / "dir/libgone.so").write_text("not an object")
    return [(["./main"], {}), (["./symbols"], {}), (["./main"], {"LD_LIBRARY_PATH": "ROOT/dir"}),
            (["./interpreter", "--list", "./main"], {}), (["./interpreter", "--list", "./symbols"], {})]


def case_preload(b):
    b.so("libreal.so", WHO % "real")
    b.so("liba.so", 'const char *who(void) { const char *(*n)(void) = dlsym(RTLD_NEXT, "who"); '
         'printf("a>"); return n(); } int puts(const char *s) { return printf("[%s]\\n", s); }')
    b.so("libb.so", 'const char *who(void) { const char *(*n)(void) = dlsym(RTLD_NEXT, "who"); '
         'printf("b>"); return n(); } __attribute__((constructor)) void c(void) { say("ctor b"); }')
    b.exe('const char *who(void); int main(void) { say("%s", who()); puts("text"); '
          'say("%d", dlsym(RTLD_NEXT, "who") != 0); return 0; }', "-Wl,-rpath,$ORIGIN", libs=["libreal.so"])
    return [(["./main"], {}), (["./main"], {"LD_PRELOAD": "ROOT/liba.so ROOT/libb.so"}),
            (["./main"], {"LD_PRELOAD": "ROOT/libb.so:\t./liba.so::"}),
            (["./main"], {"LD_PRELOAD": "libb.so", "LD_LIBRARY_PATH": "ROOT"}),
            (["./main"], {"LD_PRELOAD": "missing.so ROOT/liba.so"}),
            (["./interpreter", "--preload", "./libb.so", "./main"], {}),
            (["./interpreter", "--preload=./liba.so", "--argv0", "x", "./main"], {})]


def case_malloc_interposed(b):
    pool = """
    static char pool[1 << 20] __attribute__((aligned(16))); static size_t used; static int calls;
    void *malloc(size_t n) { calls++; void *p = pool + used; used += (n + 31) & -16; memset(p, 0xA5, n); return p; }
    void free(void *p) {} int count(void) { return calls; }
    int inside(void *p) { return (char *)p >= pool && (char *)p < pool + sizeof pool; }
    """
    b.so("libpool.so", pool + "void *realloc(void *p, size_t n) { void *q = malloc(n); if (p) memcpy(q, p, n); return q; }")
    test = """int inside(void *), count(void); int main(void) {
    char *a = strdup("x"), *c = calloc(3, 5), *g = 0; void *m = 0; size_t n = 0;
    say("%d %d %d", inside(a), inside(c), c[7]); say("%s", realpath(".", 0) ? "ok" : "no");
    errno = 0; void *p = aligned_alloc(64, 64); say("%p %d", p, errno);
    int r = posix_memalign(&m, 64, 64); say("%d", r); asprintf(&g, "%d", 5); say("%d %s", inside(g), g);
    void *h = dlopen("./libpool.so", RTLD_NOW); say("%d", h != 0); return 0; }"""
    b.exe(test, "-Wl,-rpath,$ORIGIN", libs=["libpool.so"])
    b.exe(pool + "void *realloc(void *p, size_t n) { void *q = malloc(n); return q; }" + test.replace(
        "int inside(void *), count(void);", ""), "-rdynamic", name="own")
    return [(["./main"], {}), (["./own"], {})]


def tagged(name, more=""):
    return (f'__attribute__((constructor)) static void c(void) {{ say("+{name}"); }} '
            f'__attribute__((destructor)) static void d(void) {{ say("-{name}"); }} int {name}_v; ' + more)


def case_order(b):
    # A diamond, a cycle and an unrelated tail; crti sections run as well.
    legacy = "-Wl,-init,first,-fini,last"
    b.so("libd.so", tagged("d", 'void first(void) { say("init d"); } void last(void) { say("fini d"); }'), legacy)
    b.so("libb.so", tagged("b", "int need_b(void) { extern int d_v; return d_v; }"), libs=["libd.so"])
    b.so("libc1.so", tagged("c1", "int need_c(void) { extern int d_v; return d_v; }"), libs=["libd.so"])
    b.so("liby.so", tagged("y"))
    b.so("libx.so", tagged("x", "extern int y_v; int need_x(void) { return y_v; }"), libs=["liby.so"])
    b.so("liby.so", tagged("y", "extern int x_v; int need_y(void) { return x_v; }"), libs=["libx.so"])
    main = tagged("main") + """int need_b(void), need_c(void), need_x(void);
        static void at(void) { say("atexit"); }
        int main(int c, char **v) { atexit(at); if (c > 1) { dlopen("./libz.so", RTLD_NOW); }
        say("main %d", need_b() + need_c() + need_x()); if (c > 2) _exit(4); return 0; }"""
    b.so("libz.so", tagged("z", "extern int d_v; int need_z(void) { return d_v; }"), libs=["libd.so"])
    b.exe(main, "-Wl,-rpath,$ORIGIN", libs=["libb.so", "libc1.so", "libx.so"])
    b.exe(main, "-Wl,-rpath,$ORIGIN", name="reversed", libs=["libx.so", "libc1.so", "libb.so"])
    env = {"LD_LIBRARY_PATH": "ROOT"}
    return [(["./main"], env), (["./reversed"], env), (["./main", "z"], env), (["./main", "z", "q"], env),
            (["./interpreter", "--list", "./main"], env)]


def case_constructor_effects(b):
    b.so("libinner.so", tagged("inner"))
    b.so("libouter.so", """__attribute__((constructor)) static void c(void) { say("+outer");
        void *h = dlopen("./libinner.so", RTLD_NOW); say("inner %d", h != 0);
        say("self %d", dlopen("./libouter.so", RTLD_NOW) != 0); say("-ctor"); }
        __attribute__((destructor)) static void d(void) { say("-outer %d", dlopen("./liblate.so", 2) != 0);
        say("%s", dlerror()); }""")
    b.so("liblate.so", tagged("late"))
    b.so("libleave.so", '__attribute__((constructor)) static void c(void) { say("leave"); exit(9); }')
    # Only the object opened after main registers callbacks. Both must run before its finalizer.
    b.so("libregister.so", """extern int __cxa_atexit(void (*)(void *), void *, void *);
        static void one(void) { say("one"); }
        static void two(void *s) { say("%s", (char *)s); }
        __attribute__((constructor)) static void c(void) {
            if (atexit(one) || __cxa_atexit(two, "two", 0)) _exit(8); }
        __attribute__((destructor)) static void d(void) { say("final"); }""")
    b.exe("""int main(int c, char **v) { void *h = dlopen(v[1], RTLD_NOW); say("%d", h != 0);
        say("%d", h == dlopen(v[1], RTLD_NOW)); say("close %d", dlclose(h)); return 0; }""")
    return [(["./main", "./libouter.so"], {}), (["./main", "./libleave.so"], {}), (["./main", "./libregister.so"], {})]


TLS = """
__thread int tv = 41; __thread char big[300]; static __thread long hidden = 7; __thread int zero;
__attribute__((aligned(256))) __thread int wide = 3;
int *tv_at(void) { return &tv; } long bump(void) { big[299]++; return ++hidden + big[299] + zero; }
int wide_ok(void) { return wide == 3 && (uintptr_t)&wide % 256 == 0; }
"""
USE_TLS = """
int *tv_at(void); long bump(void); int wide_ok(void); extern __thread int tv; __thread int mine = 5;
static void show(const char *s) { say("%s %d %ld %d %d %d", s, *tv_at(), bump(), wide_ok(), tv_at() == &tv, mine++); }
static void *t(void *p) { show(p); tv++; show(p); return 0; }
int main(void) { pthread_t a; show("main"); tv = 9;
  for (int i = 0; i < 3; i++) { pthread_create(&a, 0, t, "thread"); pthread_join(a, 0); } show("main");
  say("%d", dlsym(RTLD_DEFAULT, "tv") == (void *)&tv); return 0; }
"""


def case_startup_tls(b):
    runs = []
    for tag, model in (("desc", DESCRIPTORS), ("exec", "-ftls-model=initial-exec"), ("trad", TRADITIONAL)):
        b.so(f"{tag}/libt.so", TLS, model)
        b.exe(USE_TLS, "-Wl,-rpath,$ORIGIN/" + tag, model, name=tag + "-main", libs=[tag + "/libt.so"])
        runs.append(([f"./{tag}-main"], {}))
    return runs


def case_loaded_tls(b):
    b.so("libt.so", TLS, DESCRIPTORS)
    b.so("libtrad.so", TLS, TRADITIONAL)
    # musl names no symbol for a local one: it prints an unset variable.
    b.so("libie.so", "__thread int tv; int *tv_at(void) { return &tv; }", "-ftls-model=initial-exec")
    b.so("libuse.so", "extern __thread int tv; int use(void) { return ++tv; }", libs=["libt.so"])
    b.exe("""
static int *(*at)(void); static long (*bump)(void); static int (*ok)(void); static void *h; static sem_t go, done;
static void show(const char *s) { say("%s %d %ld %d %d", s, *at(), bump(), ok(), dlsym(h, "tv") == (void *)at()); }
static void *early(void *p) { sem_post(&done); sem_wait(&go); show("early"); ++*at(); show("early"); return 0; }
static void *late(void *p) { show("late"); return 0; }
int main(int c, char **v) { pthread_t a, b; sem_init(&go, 0, 0); sem_init(&done, 0, 0);
  pthread_create(&a, 0, early, 0); sem_wait(&done);
  h = dlopen(v[1], RTLD_NOW); if (!h) { say("%s", why()); _exit(1); }
  at = dlsym(h, "tv_at"); bump = dlsym(h, "bump"); ok = dlsym(h, "wide_ok");
  sem_post(&go); pthread_join(a, 0); show("main"); pthread_create(&b, 0, late, 0); pthread_join(b, 0);
  if (c > 2) { int (*use)(void) = dlsym(dlopen(v[2], RTLD_NOW), "use"); say("use %d %d", use(), *at()); }
  return 0; }""")
    return [(["./main", "./libt.so", "./libuse.so"], {"LD_LIBRARY_PATH": "ROOT"}), (["./main", "./libtrad.so"], {}),
            (["./main", "./libie.so"], {})]


def case_loaded_thread_cleanup(b):
    # The executable knows neither the key nor the mutex. A destructor still needs the image.
    b.so("libend.so", """
static pthread_key_t key;
static pthread_mutex_t mutex;
static __thread int value = 41;
static int last;
static void finish(void *p) { if (p == &value) last = value; }
void *work(void *unused) {
    pthread_mutexattr_t a;
    if (pthread_key_create(&key, finish) || pthread_setspecific(key, &value) ||
        pthread_mutexattr_init(&a) || pthread_mutexattr_setrobust(&a, PTHREAD_MUTEX_ROBUST) ||
        pthread_mutex_init(&mutex, &a) || pthread_mutexattr_destroy(&a) || pthread_mutex_lock(&mutex))
        return (void *)1;
    value++;
    return 0;
}
int check(void) {
    if (last != 42 || value != 41 || pthread_mutex_trylock(&mutex) != EOWNERDEAD) return 1;
    return pthread_mutex_consistent(&mutex) || pthread_mutex_unlock(&mutex) ||
           pthread_mutex_destroy(&mutex) || pthread_key_delete(key);
}""", DESCRIPTORS)
    b.exe("""
int main(void) {
    void *h = dlopen("./libend.so", RTLD_NOW), *result;
    if (!h) return 1;
    void *(*work)(void *) = dlsym(h, "work");
    int (*check)(void) = dlsym(h, "check");
    pthread_t t;
    if (!work || !check || pthread_create(&t, 0, work, 0) || pthread_join(t, &result) || result) return 2;
    say("cleanup %d", check());
    return 0;
}""")
    return [(["./main"], {})]


def case_many_tls(b):
    for i in range(40):
        b.so(f"m/lib{i}.so", f"__thread int v{i} = {i}; __thread char pad{i}[{i * 7 + 1}]; "
             f"int *get{i}(void) {{ return &v{i}; }}", crt=False)
    names = [f"m/lib{i}.so" for i in range(40)]
    b.exe("".join(f"int *get{i}(void);" for i in range(40)) + "int main(void) { int s = 0;" + "".join(
        f"s += *get{i}();" for i in range(40)) + ' say("%d", s); return 0; }', "-Wl,-rpath,$ORIGIN/m", name="linked", libs=names)
    b.exe("""static int *(*g[40])(void); static void *t(void *p) { long s = 0;
      for (int k = 0; k < 3; k++) for (int i = 39; i >= 0; i--) s += (*g[i]())++; return (void *)s; }
      int main(void) { char n[32]; pthread_t a[4]; for (int i = 0; i < 40; i++) { sprintf(n, "m/lib%d.so", i);
      void *h = dlopen(n, RTLD_NOW); if (!h) say("%s", why()); sprintf(n, "get%d", i); g[i] = dlsym(h, n); if (i == 20) t(0); }
      for (int i = 0; i < 4; i++) pthread_create(a + i, 0, t, 0);
      for (int i = 0; i < 4; i++) { void *r; pthread_join(a[i], &r); say("%ld", (long)r); }
      say("%ld", (long)t(0)); return 0; }""")
    return [(["./linked"], {}), (["./main"], {})]


def case_timer_tls(b):
    # Every call of a timer finds new thread data, also those of libraries that came later.
    for i in range(36):
        b.so(f"m/lib{i}.so", f"__thread int v{i} = {i}; __thread char pad{i}[{i * 7 + 1}]; "
             f"int *get{i}(void) {{ return pad{i}[{i * 7}]++ ? 0 : &v{i}; }}", crt=False)
    b.so("m/full.so", "__thread char full[8000] = {1, [7999] = 2}; char *get(void) { return full; }", crt=False)
    b.exe("""#include <signal.h>
#include <time.h>
int *get0(void); static __thread int own = 5; static int *(*g[36])(void); static char *(*full)(void); static sem_t done; static int bad, calls, idle = 2;
static void call(union sigval v) { if (idle) { idle--; sem_post(&done); return; } char *f = full(); bad += f[0]++ != 1 || f[7999]++ != 2; bad += own++ != 5; int *p = get0(); bad += !p || (*p)++ != 0;
  for (int i = 1; i < 36; i += 1 + calls % 2) { p = g[i](); bad += !p || (*p)++ != i; }
  calls++; sem_post(&done); if (calls % 3 == 0) pthread_exit(0); }
int main(void) { char n[32]; timer_t t; sem_init(&done, 0, 0);
  struct sigevent e = {.sigev_notify = SIGEV_THREAD, .sigev_notify_function = call};
  say("%d", timer_create(CLOCK_MONOTONIC, &e, &t));
  for (int i = 1; i < 36; i++) { sprintf(n, "m/lib%d.so", i);
    void *h = dlopen(n, RTLD_NOW); if (!h) say("%s", why()); sprintf(n, "get%d", i); g[i] = dlsym(h, n); }
  // The first calls use no library. The image of this thread comes after that of the timer and stays as it is.
  void *h = dlopen("m/full.so", RTLD_NOW); if (!h) say("%s", why()); full = dlsym(h, "get"); char *mine = 0;
  for (int i = 0; i < 14; i++) { timer_settime(t, 0, &(struct itimerspec){{0, 0}, {0, 1000000}}, 0); sem_wait(&done);
    if (i == 2) memset(mine = full(), 7, 8000); }
  for (int i = 0; i < 8000; i++) bad += mine[i] != 7;
  say("bad %d calls %d", bad, calls); return 0; }""", "-Wl,-rpath,$ORIGIN/m", libs=["m/lib0.so"])
    return [(["./main"], {})]


# Leaves `more` bytes of address space beyond what the program uses now.
LIMIT = """
static void limit(size_t more) { struct rlimit r; getrlimit(RLIMIT_AS, &r); unsigned long pages = 0;
  FILE *f = fopen("/proc/self/statm", "r"); if (fscanf(f, "%lu", &pages) != 1) _exit(9); fclose(f);
  r.rlim_cur = more == (size_t)-1 ? r.rlim_max : pages * sysconf(_SC_PAGESIZE) + more; setrlimit(RLIMIT_AS, &r); }
static sem_t go, done; static int *(*at[40])(void); static int count;
static void *use(void *p) { sem_post(&done); sem_wait(&go); long s = 0;
  for (int k = 0; k < 2; k++) for (int i = count; i-- > 0;) s += ++*at[i](); return (void *)s; }
static int wait_for(pthread_t *t, int n) { void *r; for (int i = 0; i < n; i++) sem_post(&go);
  for (int i = 0; i < n; i++) { pthread_join(t[i], &r); say("used %ld", (long)r); } return 0; }
"""
# main and four threads read every image, and none ends before all have: a stack that is gone is room again.
TOGETHER = LIMIT + """
static pthread_barrier_t all;
static void *old(void *p) { void *r = use(p); pthread_barrier_wait(&all); return r; }
static void start(pthread_t *t) { sem_init(&go, 0, 0); sem_init(&done, 0, 0); pthread_barrier_init(&all, 0, 5);
  for (int i = 0; i < 4; i++) { pthread_create(t + i, 0, old, 0); sem_wait(&done); } }
static int together(pthread_t *t) { long v = 0; limit(65536); for (int i = 0; i < count; i++) v += ++*at[i]();
  for (int i = 0; i < 4; i++) sem_post(&go); pthread_barrier_wait(&all); wait_for(t, 4); say("main %ld", v); return 0; }
"""


def case_reserved_tls(b):
    # Without memory the load or the new thread fails, never the first use.
    b.so("libt.so", "__thread int v = 3; __thread char big[24 << 20]; int *get(void) { return &v; }")
    b.exe(LIMIT + """int main(void) { pthread_t t[8], x; sem_init(&go, 0, 0); sem_init(&done, 0, 0);
      for (int i = 0; i < 8; i++) { pthread_create(t + i, 0, use, 0); sem_wait(&done); }
      limit(64 << 20); void *h = dlopen("./libt.so", RTLD_NOW); say("%d %s", h != 0, h ? "" : why());
      limit(-1); h = dlopen("./libt.so", RTLD_NOW); if (!h) { say("%s", why()); return 1; }
      at[0] = dlsym(h, "get"); count = 1; limit(12 << 20);
      say("create %d", pthread_create(&x, 0, use, 0)); wait_for(t, 8); say("main %d", ++*at[0]());
      limit(-1); say("create %d", pthread_create(&x, 0, use, 0)); return wait_for(&x, 1); }""")
    for i in range(40):
        b.so(f"m/lib{i}.so", f"__thread int v{i} = {i}; __thread char pad{i}[70000]; int *get{i}(void) {{ return &v{i}; }}")
    b.so("m/broken.so", "__thread int gone = 4; extern int absent; int *f(void) { return &gone + absent; }")
    b.exe(TOGETHER + """int main(void) { char n[32]; pthread_t t[4]; start(t);
      for (int i = 0; i < 40; i++) { if (i % 8 == 1) say("%d %s", !!dlopen("m/broken.so", RTLD_NOW), why());
        sprintf(n, "m/lib%d.so", i); void *h = dlopen(n, RTLD_NOW); if (!h) say("%s", why());
        sprintf(n, "get%d", i); at[i] = dlsym(h, n); }
      count = 40; return together(t); }""", name="many")
    b.exe(LIMIT + """static void *spin(void *p) { for (int i = 0; i < 300; i++) { pthread_t x;
        if (pthread_create(&x, 0, use, 0)) _exit(3); sem_post(&go); pthread_join(x, 0); } return 0; }
      int main(void) { char n[32]; pthread_t t[4]; sem_init(&go, 0, 0); sem_init(&done, 0, 0);
      for (int i = 0; i < 4; i++) pthread_create(t + i, 0, spin, 0);
      for (int i = 0; i < 40; i++) { sprintf(n, "m/lib%d.so", i); void *h = dlopen(n, RTLD_NOW); if (!h) say("%s", why());
        sprintf(n, "get%d", i); at[i] = dlsym(h, n); __atomic_store_n(&count, i + 1, __ATOMIC_SEQ_CST); usleep(500); }
      for (int i = 0; i < 4; i++) pthread_join(t[i], 0); long s = 0; for (int i = 0; i < 40; i++) s += *at[i]();
      say("%ld", s); return 0; }""", name="race")
    # Every short thread lives until a later load is over and reads all images. Whoever started
    # unseen by a load takes the part of a thread that only reads at the end, without memory.
    b.exe(TOGETHER + """static int now(void) { return __atomic_load_n(&count, __ATOMIC_SEQ_CST); }
      static void *brief(void *p) { int n = now(); while (n < 40 && now() == n) sched_yield(); n = now();
        for (int i = n; i-- > 0;) if (++*at[i]() != i + 1) _exit(4); return 0; }
      static void *spin(void *p) { while (now() < 40) { pthread_t x[2]; for (int i = 0; i < 2; i++)
        if (pthread_create(x + i, 0, brief, 0)) _exit(3); for (int i = 0; i < 2; i++) pthread_join(x[i], 0); } return 0; }
      int main(void) { char n[32]; pthread_t t[4], s[4]; start(t);
      for (int i = 0; i < 4; i++) pthread_create(s + i, 0, spin, 0);
      for (int i = 0; i < 40; i++) { sprintf(n, "m/lib%d.so", i); void *h = dlopen(n, RTLD_NOW); if (!h) say("%s", why());
        sprintf(n, "get%d", i); at[i] = dlsym(h, n); __atomic_store_n(&count, i + 1, __ATOMIC_SEQ_CST); }
      for (int i = 0; i < 4; i++) pthread_join(s[i], 0); return together(t); }""", name="counted")
    return [(["./main"], {}), (["./many"], {}), (["./race"], {}), (["./counted"], {})]


# Puts a pattern into all registers, asks for v and counts what changed. Only
# rax and the flags may. With AVX the upper halves of ymm0 to ymm15 count too.
PROBE_X86 = """__thread long v = 5; __thread long w[4096]; long run(void) { unsigned char want[512], got[512];
  long good, *at; int avx = __builtin_cpu_supports("avx"); unsigned long in[14], out[14];
  for (int i = 0; i < 512; i++) want[i] = got[i] = i * 7 + 3;
  for (int i = 0; i < 14; i++) in[i] = 0x1111111111111111ul * (i + 1);
  struct { void *want, *got, *in, *out; long avx; } a = {want, got, in, out, avx};
  __asm__ volatile("push %%rbp\\n push %%rbx\\n sub $24,%%rsp\\n mov %%rax,(%%rsp)\\n mov (%%rax),%%rcx\\n"
    " cmpl $0,32(%%rax)\\n je 1f\\n"
    " .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15\\n vmovdqu 32*\\\\n(%%rcx),%%ymm\\\\n\\n .endr\\n jmp 2f\\n1:\\n"
    " .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15\\n movdqu 32*\\\\n(%%rcx),%%xmm\\\\n\\n .endr\\n2:\\n"
    " mov 16(%%rax),%%rax\\n mov (%%rax),%%rbx\\n mov 8(%%rax),%%rcx\\n mov 16(%%rax),%%rdx\\n mov 24(%%rax),%%rsi\\n"
    " mov 32(%%rax),%%rdi\\n mov 40(%%rax),%%rbp\\n mov 48(%%rax),%%r8\\n mov 56(%%rax),%%r9\\n mov 64(%%rax),%%r10\\n"
    " mov 72(%%rax),%%r11\\n mov 80(%%rax),%%r12\\n mov 88(%%rax),%%r13\\n mov 96(%%rax),%%r14\\n mov 104(%%rax),%%r15\\n"
    " lea v@tlsdesc(%%rip),%%rax\\n call *v@tlscall(%%rax)\\n mov %%rax,8(%%rsp)\\n"
    " mov (%%rsp),%%rax\\n mov 24(%%rax),%%rax\\n mov %%rbx,(%%rax)\\n mov %%rcx,8(%%rax)\\n mov %%rdx,16(%%rax)\\n"
    " mov %%rsi,24(%%rax)\\n mov %%rdi,32(%%rax)\\n mov %%rbp,40(%%rax)\\n mov %%r8,48(%%rax)\\n mov %%r9,56(%%rax)\\n"
    " mov %%r10,64(%%rax)\\n mov %%r11,72(%%rax)\\n mov %%r12,80(%%rax)\\n mov %%r13,88(%%rax)\\n mov %%r14,96(%%rax)\\n"
    " mov %%r15,104(%%rax)\\n mov (%%rsp),%%rax\\n mov 8(%%rax),%%rcx\\n cmpl $0,32(%%rax)\\n je 3f\\n"
    " .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15\\n vmovdqu %%ymm\\\\n,32*\\\\n(%%rcx)\\n .endr\\n vzeroupper\\n jmp 4f\\n3:\\n"
    " .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15\\n movdqu %%xmm\\\\n,32*\\\\n(%%rcx)\\n .endr\\n4:\\n"
    " mov 8(%%rsp),%%rax\\n add %%fs:0,%%rax\\n add $24,%%rsp\\n pop %%rbx\\n pop %%rbp\\n"
    : "=a"(at) : "0"(&a) : "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15", "cc", "memory",
      "xmm0", "xmm1", "xmm2", "xmm3", "xmm4", "xmm5", "xmm6", "xmm7", "xmm8", "xmm9", "xmm10", "xmm11", "xmm12", "xmm13",
      "xmm14", "xmm15");
  good = *at; for (int i = 0; i < 14; i++) good += 1000l * (in[i] != out[i]);
  for (int i = 0; i < 512; i++) good += 1000000l * (want[i] != got[i]); return good; }"""


def case_tlsdesc_registers(b):
    # A descriptor call may change x0 only, even when it creates the image.
    b.so("libt.so", PROBE_X86 if X86 else """__thread long v = 5; __thread long w[4096];
      __asm__(".text\\n.globl probe\\nprobe:\\n stp x29,x30,[sp,#-16]!\\n"
      " mov x9,#9\\n mov x10,#10\\n mov x15,#15\\n mov x17,#17\\n mov x2,#2\\n mov x7,#7\\n"
      " fmov d0,#1.0\\n fmov d7,#2.0\\n fmov d16,#3.0\\n fmov d31,#4.0\\n cmp x9,x9\\n"
      " adrp x0,:tlsdesc:v\\n ldr x1,[x0,:tlsdesc_lo12:v]\\n add x0,x0,:tlsdesc_lo12:v\\n .tlsdesccall v\\n blr x1\\n"
      " cset x3,eq\\n mrs x4,tpidr_el0\\n ldr x0,[x4,x0]\\n add x0,x0,x9\\n add x0,x0,x10\\n add x0,x0,x15\\n"
      " add x0,x0,x17\\n add x0,x0,x2\\n add x0,x0,x7\\n add x0,x0,x3,lsl #8\\n fadd d0,d0,d7\\n fadd d16,d16,d31\\n"
      " fadd d0,d0,d16\\n fcvtzs x1,d0\\n add x0,x0,x1,lsl #12\\n ldp x29,x30,[sp],#16\\n ret\\n");
      long probe(void); long run(void) { return probe(); }""", *(["-mno-red-zone"] if X86 else []))
    b.exe("""static long (*f)(void); static void *t(void *p) { say("%ld %ld", f(), f()); return 0; }
      int main(void) { void *h = dlopen("./libt.so", RTLD_NOW); if (!h) say("%s", why()); f = dlsym(h, "run"); t(0);
      pthread_t a; pthread_create(&a, 0, t, 0); pthread_join(a, 0); return 0; }""")


def case_modes(b):
    # musl dies when it stores a late import behind RELRO; tests/loader/crafted.py looks at that.
    b.so("libneeds.so", "extern int supplied(void) __attribute__((weak)); int later(void); extern int datum;"
         "int call(void) { return later(); } int *data(void) { return &datum; } int plain(void) { return 1; }",
         "-Wl,-z,lazy,-z,norelro,--allow-shlib-undefined")
    b.so("libneeds_now.so", "int later(void); int call(void) { return later(); } int plain(void) { return 2; }", "-Wl,-z,now")
    b.so("libgives.so", "int later(void) { return 77; } int datum = 5;")
    b.exe("""int main(int c, char **v) { void *g, *h; int (*f)(void);
      say("noload %d %s", dlopen("./libneeds.so", RTLD_NOLOAD) != 0, why());
      h = dlopen("./libneeds.so", RTLD_NOW); say("now %d %s", h != 0, why());
      h = dlopen("./libneeds_now.so", RTLD_LAZY); say("bind-now %d %s", h != 0, why());
      say("default %d %s", dlsym(RTLD_DEFAULT, "plain") != 0, why());
      h = dlopen("./libneeds.so", RTLD_LAZY); say("lazy %d %s", h != 0, why());
      f = dlsym(h, "plain"); say("%d", f()); say("noload %d", dlopen("./libneeds.so", RTLD_NOLOAD) == h);
      g = dlopen("./libgives.so", RTLD_NOW); say("local %d", dlsym(RTLD_DEFAULT, "later") != 0); dlerror();
      say("global %d", dlopen("./libgives.so", RTLD_NOW | RTLD_GLOBAL) == g);
      say("visible %d", dlsym(RTLD_DEFAULT, "later") != 0);
      dlopen("./libany.so", RTLD_NOW); dlerror(); f = dlsym(h, "call"); say("%d", f());
      int *(*d)(void) = dlsym(h, "data"); say("%d", *d());
      h = dlopen("./libneeds_now.so", RTLD_NOW); f = dlsym(h, "call"); say("retry %d", f()); return 0; }""")


def case_handles(b):
    b.so("libdeep.so", "int deep(void) { return 3; } int both(void) { return 30; }")
    b.so("libtop.so", "int deep(void); int top(void) { return deep(); } int both(void) { return 20; }", libs=["libdeep.so"])
    b.so("libalias.so", "int alias(void) { return 1; }")
    (b.root / "libcopy.so").symlink_to("libalias.so")
    b.exe("""int both(void) { return 10; } int main(void) { char junk[64] = {0}; struct link_map *m; int (*f)(void);
      void *h = dlopen("./libtop.so", RTLD_NOW), *self = dlopen(0, RTLD_NOW);
      f = dlsym(h, "both"); say("%d", f()); f = dlsym(self, "both"); say("%d", f ? f() : -1);
      f = dlsym(h, "deep"); say("%d", f()); say("%d %s", dlsym(self, "deep") != 0, why());
      say("%d %d", dlsym(h, "printf") == (void *)printf, dlsym(h, "nothing") != 0); say("%s", why()); say("%s", why());
      say("%d", dlclose(h)); say("%d", dlclose(junk)); say("%.22s", why());
      say("%d", dlsym(junk, "x") != 0); say("%.22s", why());
      say("%d %s", dlinfo(h, RTLD_DI_LINKMAP, &m), m->l_name); say("%d %s", dlinfo(h, 77, &m), why());
      for (m = m; m->l_prev; m = m->l_prev); for (; m; m = m->l_next) say("[%s]", m->l_name);
      void *a = dlopen("./libalias.so", 2), *c = dlopen("./libcopy.so", 2); say("same file %d", a == c);
      say("libc %d %d", dlopen("libc.so", 2) == dlopen("libpthread.so.0", 2), dlopen("libm.so.6", 2) != 0);
      say("%d %s", dlopen("", 2) != 0, why()); say("%d %s", dlopen("/", 2) != 0, why());
      say("%d %s", dlopen("libtop.so", 2) != 0, why()); return 0; }""", "-rdynamic")
    env = {"LD_LIBRARY_PATH": "ROOT"}
    return [(["./main"], env)]


def case_addresses(b):
    b.so("liba.so", """int sized(void) { return 1; } static int quiet(void) { return 2; } void *q(void) { return quiet; }
      int data[4]; __asm__(".globl unsized\\n.type unsized,%function\\nunsized: ret\\n nop\\n");""")
    b.exe("""extern int unsized(void); void *q(void); int sized(void); extern int data[4];
      static void show(const char *s, void *p) { Dl_info i = {0}; int r = dladdr(p, &i);
        say("%s %d %s %s %d %d", s, r, r ? i.dli_fname : "", i.dli_sname ? i.dli_sname : "-",
            i.dli_saddr ? (int)((char *)p - (char *)i.dli_saddr) : -1, i.dli_fbase != 0); }
      static int cb(struct dl_phdr_info *i, size_t n, void *d) { int load = 0; for (int k = 0; k < i->dlpi_phnum; k++)
        load += i->dlpi_phdr[k].p_type == PT_LOAD; say("%s %d %llu %llu %zu %d %zu", i->dlpi_name, load > 0, i->dlpi_adds,
        i->dlpi_subs, i->dlpi_tls_modid, i->dlpi_tls_data != 0, n); return *(int *)d && --*(int *)d == 0 ? 6 : 0; }
      __thread int t; int main(void) { int all = 0, two = 2; Dl_info i; t++;
        show("main", main); show("sized", (void *)sized); show("inside", (char *)sized + 4); show("quiet", q());
        show("data", data + 2); show("past", data + 4); show("unsized", dlsym(RTLD_DEFAULT, "unsized"));
        dladdr((void *)sized, &i); show("header", (char *)i.dli_fbase + 8); /* No symbol is that low. */
        show("stack", &all); show("null", 0); show("heap", malloc(4));
        dladdr((void *)printf, &i); say("printf %s", i.dli_sname);
        say("%d", dl_iterate_phdr(cb, &all)); dlopen("./liba.so", 2); say("%d", dl_iterate_phdr(cb, &two)); return 0; }""",
          "-Wl,-rpath,$ORIGIN", "-rdynamic", libs=["liba.so"])


def case_link_formats(b):
    code = """extern char **environ; extern int optind; int number = 4, *pointer = &number, *table[40] = {&number, [39] = &number};
      static int bss[30000]; extern int missing(void) __attribute__((weak));
      int main(int c, char **v) { fprintf(stdout, "%d %d %d %d\\n", *pointer, *table[39], bss[29999], missing != 0);
      optind = 1; int o = getopt(c, v, "a"); say("%c %d %d", o, optind, environ != 0); return 0; }"""
    runs = []
    for name, flags in {
        "nopie": ["-fno-pie", "-no-pie"], "pie": [], "relr": ["-Wl,-z,pack-relative-relocs"],
        "separate": ["-Wl,-z,separate-code"], "small": ["-Wl,-z,max-page-size=4096"], "norelro": ["-Wl,-z,norelro"],
        "sysv": ["-Wl,--hash-style=sysv"], "gnu": ["-Wl,--hash-style=gnu"], "lazy": ["-Wl,-z,lazy"],
        "execstack": ["-Wl,-z,execstack"], "omagic": ["-Wl,-z,noseparate-code,-z,max-page-size=65536"],
        "noplt": ["-fno-plt"],
    }.items():
        b.exe(code, *flags, name=name)
        runs.append(([f"./{name}", "-a"], {"X": "1"}))
        runs.append((["./interpreter", f"./{name}", "-a"], {}))
    return runs


def case_library_formats(b):
    names = []
    for name, flags in {
        "relr": ["-Wl,-z,pack-relative-relocs"], "sysv": ["-Wl,--hash-style=sysv"], "gnu": ["-Wl,--hash-style=gnu"],
        "small": ["-Wl,-z,max-page-size=4096"], "norelro": ["-Wl,-z,norelro"], "symbolic": ["-Wl,-Bsymbolic"],
        "text": ["-Wl,-z,notext", "-mcmodel=small"],
    }.items():
        b.so(f"lib{name}.so", f"""int {name}_n = 3; int *{name}_p[100] = {{[2] = &{name}_n, [99] = &{name}_n}}; int {name}_bss[9999];
          int {name}(void) {{ {name}_bss[9998]++; return *{name}_p[99] + *{name}_p[2] + {name}_bss[9998]; }}""", *flags)
        names.append(name)
    b.exe("int main(void) {" + "".join(f"""{{ void *h = dlopen("./lib{n}.so", RTLD_NOW); int (*f)(void) = h ? dlsym(h, "{n}") : 0;
        say("{n} %d %s", f ? f() : -1, why()); }}""" for n in names) + "return 0; }")


def case_versions(b):
    (b.root / "v.map").write_text("V1 { global: old_only; api; };\nV2 { global: api; } V1;\n")
    b.so("libv.so", """int api1(void) { return 1; } int api2(void) { return 2; } int old1(void) { return 9; }
      __asm__(".symver api1,api@V1\\n.symver api2,api@@V2\\n.symver old1,old_only@V1");""",
         "-Wl,--version-script=v.map", "-Wl,--undefined-version")
    b.exe("""int api(void); int main(void) { int (*f)(void) = dlsym(RTLD_DEFAULT, "api"); say("%d %d", api(), f());
      say("%d %s", dlsym(RTLD_DEFAULT, "old_only") != 0, why()); return 0; }""", "-Wl,-rpath,$ORIGIN", libs=["libv.so"])


def case_bad_files(b):
    good = b.so("libgood.so", "int good(void) { return 1; }").read_bytes()
    make = {"empty": b"", "short": good[:40], "magic": b"\x7fELG" + good[4:], "text": b"#!/bin/sh\n" * 40,
            "cut": good[:200], "relocatable": good[:16] + b"\x01\x00" + good[18:],
            "nophdr": good[:56] + b"\x00\x00" + good[58:]}
    for name, data in make.items():
        (b.root / f"lib{name}.so").write_bytes(data)
    (b.root / "libdir.so").mkdir()
    (b.root / "libnoperm.so").write_bytes(good)
    (b.root / "libnoperm.so").chmod(0)
    (b.root / "libloop.so").symlink_to("libloop.so")
    b.exe("int main(int c, char **v) { for (int i = 1; i < c; i++) { errno = 0; void *h = dlopen(v[i], RTLD_NOW); "
          'say("%s %d %s", v[i], h != 0, why()); } return 0; }')
    files = [f"./lib{n}.so" for n in (*make, "dir", "noperm", "loop", "good", "absent")]
    return [(["./main", *files], {}), *((["./interpreter", f"./lib{n}.so"], {}) for n in ("empty", "text", "dir", "absent"))]


class Elf:
    """A library whose headers can be changed. Fields are those of elf(5)."""
    HEADER = dict(type=(16, "H"), phoff=(32, "Q"), phentsize=(54, "H"), phnum=(56, "H"))
    SEGMENT = dict(type=(0, "I"), flags=(4, "I"), offset=(8, "Q"), vaddr=(16, "Q"), filesz=(32, "Q"),
                   memsz=(40, "Q"), align=(48, "Q"))

    def __init__(self, data):
        self.data = bytearray(data)

    def set(self, field, value):
        at, kind = self.HEADER[field]
        struct.pack_into("<" + kind, self.data, at, value)
        return self

    def get(self, field):
        at, kind = self.HEADER[field]
        return struct.unpack_from("<" + kind, self.data, at)[0]

    def segments(self, kind):
        size, start = self.get("phentsize"), self.get("phoff")
        places = [start + i * size for i in range(self.get("phnum"))]
        return [p for p in places if struct.unpack_from("<I", self.data, p)[0] == kind]

    def change(self, kind, nth=0, **fields):
        for name, value in fields.items():
            at, form = self.SEGMENT[name]
            struct.pack_into("<" + form, self.data, self.segments(kind)[nth] + at, value & (1 << 8 * struct.calcsize(form)) - 1)
        return self

    def moved(self, extra=0, gap=0):
        """The headers at the end of the file, with `extra` unused ones."""
        start, size = self.get("phoff"), self.get("phentsize") * self.get("phnum")
        table = self.data[start:start + size]
        self.data += bytes(-len(self.data) % 8 + gap)
        self.set("phoff", len(self.data)).set("phnum", self.get("phnum") + extra)
        self.data += table + bytes(self.get("phentsize") * extra)
        return self


PT_LOAD, PT_DYNAMIC, PT_INTERP, PT_TLS = 1, 2, 3, 7
OPENER = """int main(int c, char **v) { for (int i = 1; i < c; i++) { void *h = dlopen(v[i], RTLD_NOW);
  int (*f)(void) = h ? dlsym(h, "sum") : 0; if (f) say("%s: %d", v[i], f()); else say("%s", why()); } return 0; }"""


def damaged(b, changes):
    """Write one changed copy of a library for each entry. None changes nothing."""
    b.so("libgood.so", """int data = 3; int zero[5000]; __thread int t = 5; static int *at = &data;
      int sum(void) { int s = *at + t; for (int i = 0; i < 5000; i++) s += zero[i]; return s; }""")
    data = (b.root / "libgood.so").read_bytes()
    for name, change in changes.items():
        elf = Elf(data)
        (b.root / name).write_bytes(bytes((change(elf) or elf).data))
    b.exe(OPENER)
    return ["./main", *("./" + name for name in changes)]


def cut(size):
    def change(elf):
        del elf.data[size:]
    return change


def case_damaged_headers(b):
    """Every number of the headers that both libraries judge before they use it."""
    changes = {"same": lambda e: None}
    for size in (0, 1, 16, 63, 64, 65, 119, 120, 200, 400):
        changes[f"cut{size}"] = cut(size)
    for kind in (0, 1, 4, 0xffff):
        changes[f"type{kind}"] = lambda e, kind=kind: e.set("type", kind)
    changes["type2"] = lambda e: e.set("type", 2)
    for place in (1 << 63, 1 << 40, (1 << 63) - 1):
        changes[f"phoff{place:x}"] = lambda e, place=place: e.set("phoff", place)
    changes["phoff-end"] = lambda e: e.set("phoff", len(e.data) - 20)
    changes["phoff-past"] = lambda e: e.set("phoff", len(e.data))
    for count in (0, 1, 2, 0xffff):
        changes[f"phnum{count}"] = lambda e, count=count: e.set("phnum", count)
    changes["phentsize0"] = lambda e: e.set("phentsize", 0)
    changes["no-dynamic"] = lambda e: e.change(PT_DYNAMIC, type=0)
    changes["dynamic-zero"] = lambda e: e.change(PT_DYNAMIC, vaddr=0)
    changes["high-segment"] = lambda e: e.change(PT_LOAD, 1, vaddr=1 << 62)
    changes["tls-behind"] = lambda e: e.change(PT_TLS, vaddr=0x40000000, filesz=0)
    # The same table where the first read does not see it, and one that is
    # too large for the buffer.
    changes["moved"] = lambda e: e.moved()
    changes["moved-odd"] = lambda e: e.moved(gap=3)
    changes["larger"] = lambda e: e.moved(extra=9)
    changes["largest"] = lambda e: e.moved(extra=900)
    changes["larger-cut"] = lambda e: (e.moved(extra=900), cut(len(e.data) - 60)(e)) and None
    return [(damaged(b, changes), {})]


def case_refused_headers(b):
    """Numbers with which musl reads or writes next to the file's own memory, or
    uses a variable without a value. Most of them end its process. They are refused
    here, and other libraries still load afterwards."""
    top = 1 << 64
    changes = {
        "wraps": lambda e: e.change(PT_LOAD, 1, memsz=-0x1000),
        "wraps-file": lambda e: e.change(PT_LOAD, 1, filesz=-0x1000, memsz=-0x800),
        "below": lambda e: e.change(PT_LOAD, 1, vaddr=top - 0x20000, filesz=0x100, memsz=0x40000),
        "dynamic-out": lambda e: e.change(PT_DYNAMIC, vaddr=0x40000000),
        "dynamic-top": lambda e: e.change(PT_DYNAMIC, vaddr=top - 8),
        "tls-out": lambda e: e.change(PT_TLS, vaddr=0x40000000),
        "tls-long": lambda e: e.change(PT_TLS, filesz=0x40000000, memsz=0x40000000),
        "tls-more": lambda e: e.change(PT_TLS, filesz=64, memsz=4),
        "short-step": lambda e: e.moved(gap=1).set("phentsize", 1).set("phnum", 2),
    }
    # The end of the table is beyond the last address, so musl looks for it
    # below its buffer.
    ends = {"end1": lambda e: e.set("phoff", top - 1), "end56": lambda e: e.set("phoff", top - 56)}
    changes["no-load"] = lambda e: [e.change(PT_LOAD, type=0) for _ in e.segments(PT_LOAD)] and None
    argv = damaged(b, {**changes, **ends})
    text = "".join(f"Error loading shared library ./{name}: Exec format error\n" for name in changes)
    text += "".join(f"Error loading shared library ./{name}: Invalid argument\n" for name in ends)
    return [([*argv, "./libgood.so"], {}, text + "./libgood.so: 8\n")]


def case_other_libc(b):
    lib = b.musl / "lib/libc.so"
    (b.root / "other").mkdir()
    (b.root / "other/libother.so").write_bytes(lib.read_bytes())
    b.exe('int main(void) { void *h = dlopen("./other/libother.so", RTLD_NOW); say("%d %d", h == dlopen("libc.so", 2), '
          'dlsym(h, "printf") == (void *)printf); return 0; }')


def case_command_line(b):
    b.so("libq.so", "int q(void) { return 1; }")
    b.exe('int q(void); int main(int c, char **v) { for (int i = 0; i < c; i++) printf("<%s>", v[i]); '
          'say("%s", getenv("E") ? getenv("E") : "-"); say("%s %s", program_invocation_name, program_invocation_short_name); '
          'return c + q(); }', "-Wl,-rpath,$ORIGIN", libs=["libq.so"])
    (b.root / "ldd").symlink_to("interpreter")
    i = "./interpreter"
    return [(["./main", "a", ""], {"E": "1"}), ([i, "./main", "--list"], {"E": "2"}), ([i, "main"], {}), ([i, "--", "./main", "x"], {}),
            ([i, "--argv0=name/x", "./main", "y"], {}), ([i, "--argv0", "n", "--list", "./main"], {}), (["./ldd", "./main"], {}),
            (["./ldd"], {}), ([i], {}), ([i, "--"], {}), ([i, "--bogus", "./main"], {}), ([i, "--listing", "./main"], {}),
            ([i, "--preload"], {}), ([i, "--library-pathx", "./main"], {}), ([i, "-x", "./main"], {}), ([i, "./none"], {})]


def case_legacy_names(b):
    # Imports that only the interpreter resolves in programs built long ago.
    names = ["fopen64", "stat64", "lseek64", "mmap64", "readdir64_r", "open64", "tmpfile64", "nope64", "strlen64"]
    b.so("libstub.so", "".join(f"int {n}(void) {{ return 0; }}" for n in names))
    b.exe("".join(f"extern int {n}(void) __attribute__((weak));" for n in names) + "int main(void) {"
          + "".join(f'say("{n} %d", {n} != 0);' for n in names)
          + 'say("%d %d", (void *)lseek64 == (void *)lseek, dlsym(RTLD_DEFAULT, "lseek64") != 0); return 0; }',
          "-Wl,-rpath,$ORIGIN", libs=["libstub.so"])
    b.so("libstub.so", "int unrelated;")


def case_threads(b):
    b.so("libslow.so", """static int ready; __attribute__((constructor)) static void c(void) { usleep(80000); ready = 1; }
      int is_ready(void) { return ready; }""")
    for i in range(6):
        b.so(f"libp{i}.so", f"__thread int t{i} = {i}; int *g{i}(void) {{ return &t{i}; }}")
    b.exe("""static void *slow(void *p) { void *h = dlopen("./libslow.so", RTLD_NOW); return (void *)(long)((int (*)(void))dlsym(h, "is_ready"))(); }
      static void *mix(void *p) { long s = 0; for (int k = 0; k < 30; k++) for (int i = 0; i < 6; i++) { char n[24];
        sprintf(n, "./libp%d.so", i); void *h = dlopen(n, RTLD_NOW); sprintf(n, "g%d", i); int *(*g)(void) = dlsym(h, n); s += (*g())++; }
        return (void *)s; }
      int main(void) { pthread_t a[8]; void *r; for (int i = 0; i < 4; i++) pthread_create(a + i, 0, slow, 0);
        for (int i = 0; i < 4; i++) { pthread_join(a[i], &r); say("%ld", (long)r); }
        for (int i = 0; i < 8; i++) pthread_create(a + i, 0, mix, 0);
        for (int i = 0; i < 8; i++) { pthread_join(a[i], &r); say("%ld", (long)r); } return 0; }""")


FORK_TRIALS = 60


def case_fork(b):
    b.so("libf.so", "__thread int t = 6; int *g(void) { return &t; }")
    b.so("libe.so", "int e(void) { return 8; }")
    b.exe("""static int stop;
      static void *churn(void *p) { while (!__atomic_load_n(&stop, __ATOMIC_RELAXED)) dlopen("./libf.so", RTLD_NOW); return 0; }
      int main(void) { pthread_t a; int good = 0;
        if (pthread_create(&a, 0, churn, 0)) return 2;
        for (int i = 0; i < TRIALS; i++) {
          pid_t p = fork();
          if (!p) { alarm(5); void *h = dlopen("./libe.so", RTLD_NOW);
            int (*e)(void) = h ? dlsym(h, "e") : 0;
            if (!e || e() != 8) _exit(1);
            h = dlopen("./libf.so", RTLD_NOW);
            int *(*g)(void) = h ? dlsym(h, "g") : 0;
            _exit(g && *g() == 6 ? 0 : 2);
          }
          if (p < 0) { perror("fork"); return 2; }
          int s; pid_t waited;
          do { waited = waitpid(p, &s, 0); } while (waited < 0 && errno == EINTR);
          if (waited != p) { perror("waitpid"); return 2; }
          if (WIFSIGNALED(s)) fprintf(stderr, "child %d: signal %d\\n", i, WTERMSIG(s));
          else if (s) fprintf(stderr, "child %d: exit %d\\n", i, WEXITSTATUS(s));
          else good++;
        }
        __atomic_store_n(&stop, 1, __ATOMIC_RELAXED);
        if (pthread_join(a, 0)) return 2;
        say("%d", good); return 0;
      }""", f"-DTRIALS={FORK_TRIALS}")


def case_stack_size(b):
    code = """static void *t(void *p) { pthread_attr_t a; size_t n; pthread_getattr_np(pthread_self(), &a);
      pthread_attr_getstacksize(&a, &n); say("%zu", n >> 12); return 0; }
      int main(int c, char **v) { pthread_t a; pthread_attr_t d; size_t n; if (c > 1) dlopen(v[1], 2);
      pthread_getattr_default_np(&d); pthread_attr_getstacksize(&d, &n);
      say("%zu", n); pthread_create(&a, 0, t, 0); pthread_join(a, 0); return 0; }"""
    b.exe(code)
    b.exe(code, "-Wl,-z,stack-size=1048576", name="one")
    b.exe(code, "-Wl,-z,stack-size=99999999", name="huge")
    b.so("libstack.so", "int s;", "-Wl,-z,stack-size=2097152")
    b.exe(code + "extern int s; int *use = &s;", "-Wl,-rpath,$ORIGIN", name="dep", libs=["libstack.so"])
    return [(["./main"], {}), (["./one"], {}), (["./huge"], {}), (["./dep"], {}), (["./main", "./libstack.so"], {}),
            (["./interpreter", "./one"], {})]


def case_rollback(b):
    # A load that fails after its dependencies were mapped leaves nothing.
    b.so("libok.so", tagged("ok", "__thread int okt = 1; int okf(void) { return okt; }"))
    b.so("libbroken.so", "int undefined_function(void); int okf(void); int go(void) { return undefined_function() + okf(); }",
         "-Wl,-z,now,--allow-shlib-undefined", libs=["libok.so"])
    b.so("libtree.so", "int go(void); int tree(void) { return go(); }", "-Wl,--allow-shlib-undefined", libs=["libbroken.so"])
    b.exe("""static int maps(void) { char l[600]; int n = 0; FILE *f = fopen("/proc/self/maps", "r");
        while (fgets(l, sizeof l, f)) n += strstr(l, "/libok") || strstr(l, "/libbroken") || strstr(l, "/libtree"); fclose(f); return n; }
      static int cb(struct dl_phdr_info *i, size_t n, void *d) { ++*(int *)d; return 0; }
      int main(void) { for (int i = 0; i < 40; i++) { void *h = dlopen("libtree.so", RTLD_NOW); if (h || i < 2) say("%d %s", h != 0, why()); }
      int n = 0; dl_iterate_phdr(cb, &n); say("maps %d objects %d", maps(), n);
      void *h = dlopen("libok.so", RTLD_NOW); int (*f)(void) = dlsym(h, "okf"); say("%d", f()); return 0; }""")
    return [(["./main"], {"LD_LIBRARY_PATH": "ROOT"})]


def case_repeated(b):
    # A library that is there, and one that is nowhere, any number of times: no memory is lost.
    b.so("lib/libhere.so", WHO % "here")
    b.exe("""static long pages(void) { long n = 0; FILE *f = fopen("/proc/self/statm", "r"); if (fscanf(f, "%ld", &n) != 1) _exit(9); fclose(f); return n * sysconf(_SC_PAGESIZE); }
      int main(void) { int here = 0, gone = 0; long before = 0;
      for (int i = 0; i < 100100; i++) { if (i == 100) before = pages(); here += dlopen("libhere.so", RTLD_NOW) != 0; }
      for (int i = 0; i < 40000; i++) gone += dlopen("libgone.so", RTLD_NOW) != 0;
      say("here %d gone %d more %d", here, gone, pages() - before > 1 << 20); return 0; }""", "-Wl,-rpath,$ORIGIN/lib")
    return [(["ROOT/main"], {})]


def case_known_name(b):
    # A name without a slash finds a loaded library of that name, also where no search does.
    b.so("lib/libnear.so", WHO % "near")
    b.exe("""const char *who(void); int main(void) { say("%s", who()); say("%d", chdir("/"));
      void *h = dlopen("libnear.so", RTLD_NOW); const char *(*f)(void) = h ? dlsym(h, "who") : 0; say("%d", f == who);
      say("%d %s", dlopen("ibnear.so", RTLD_NOW) != 0, why()); say("%d", dlopen("lib/libnear.so", RTLD_NOW) != 0); return 0; }""",
          "-Wl,-rpath,lib", libs=["lib/libnear.so"])


def case_later_users(b):
    # The handle of a library that comes later finds what those before it have.
    b.so("lib1.so", "int f1(void) { return 1; }")
    b.so("lib2.so", "int f1(void); int f2(void) { return 1 + f1(); }", libs=["lib1.so"])
    b.so("lib3.so", "int f2(void); int f3(void) { return 1 + f2(); }", libs=["lib2.so"])
    b.so("lib4.so", "int f3(void); int f4(void) { return 1 + f3(); }", libs=["lib3.so"])
    b.exe("""int main(void) { char n[] = "f0"; dlopen("lib3.so", RTLD_NOW); void *h = dlopen("lib4.so", RTLD_NOW);
      for (int i = 1; i < 5; i++) { n[1] = '0' + i; int (*f)(void) = dlsym(h, n); say("%d", f ? f() : -1); } return 0; }""")
    return [(["./main"], {"LD_LIBRARY_PATH": "ROOT"})]


def case_lazy_rollback(b):
    # What a refused library still wanted is forgotten with it.
    late = "int late%s(void); int go%s(void) { return late%s(); }"
    lazy = "-Wl,-z,lazy,-z,norelro,--allow-shlib-undefined"
    b.so("libbad2.so", (late % (("2",) * 3)) + "extern int nowhere; int *at = &nowhere;", lazy)
    b.so("libbad1.so", (late % (("1",) * 3)) + "int go2(void); int all(void) { return go1() + go2(); }", lazy, libs=["libbad2.so"])
    b.so("libfin2.so", late % (("2",) * 3), lazy)
    b.so("libfin1.so", (late % (("1",) * 3)) + "int go2(void); int all(void) { return go1() + go2(); }", lazy, libs=["libfin2.so"])
    b.so("libgive.so", "int late1(void) { return 3; } int late2(void) { return 4; }")
    b.exe("""int main(void) { for (int i = 0; i < 20; i++) { void *h = dlopen("libbad1.so", RTLD_LAZY); if (h || !i) say("%d %s", h != 0, why()); }
      // Whatever memory the refused libraries gave back has other contents now.
      for (size_t n = 16; n <= 4096; n += 16) for (int i = 0; i < 8; i++) { void *p = malloc(n); if (p) memset(p, 0x5a, n); }
      void *h = dlopen("libfin1.so", RTLD_LAZY); say("%d", h != 0); say("%d", dlopen("libgive.so", RTLD_NOW | RTLD_GLOBAL) != 0);
      int (*f)(void) = dlsym(h, "all"); say("%d", f()); return 0; }""")
    return [(["./main"], {"LD_LIBRARY_PATH": "ROOT"})]


def case_segments_only(b):
    # The thread data without a value have addresses behind the segments, where the library has nothing.
    b.so("libbig.so", "__thread char big[8 << 20]; __thread int set = 1; char *get(void) { return big + set; }")
    b.exe("""static size_t base, from, to; static int cb(struct dl_phdr_info *i, size_t n, void *d) { if (!strstr(i->dlpi_name, "libbig")) return 0;
      base = i->dlpi_addr; for (int k = 0; k < i->dlpi_phnum; k++) { const ElfW(Phdr) *p = i->dlpi_phdr + k;
        if (p->p_type == PT_LOAD && p->p_vaddr + p->p_memsz > from) from = p->p_vaddr + p->p_memsz;
        if (p->p_type == PT_TLS) to = p->p_vaddr + p->p_memsz; } return 1; }
      int main(void) { Dl_info i, own; int bad = 0; void *h = dlopen("./libbig.so", RTLD_NOW); dl_iterate_phdr(cb, 0);
      say("%d %d", dladdr(dlsym(h, "get"), &own), to > from + (4 << 20));
      for (size_t at = (from + 4095) & -4096UL; at < to; at += 4096) bad += dladdr((void *)(base + at), &i) && i.dli_fbase == own.dli_fbase;
      say("bad %d", bad); return 0; }""")


def dynamic_section(data):
    """A reader of words, the place in the file of an address, and the place of each tag."""
    word = lambda at: struct.unpack_from("<Q", data, at)[0]
    heads = [struct.unpack_from("<IIQQQQQQ", data, word(32) + 56 * i) for i in range(struct.unpack_from("<H", data, 56)[0])]
    place = lambda v: next(v - h[3] + h[2] for h in heads if h[0] == PT_LOAD and h[3] <= v < h[3] + h[5])
    at = next(h[2] for h in heads if h[0] == PT_DYNAMIC)
    tags = {}
    while word(at):
        tags[word(at)] = at
        at += 16
    return word, place, tags


def case_packed_library(b):
    # The linker of AArch64 may not know packed relocations, so the one relocation is packed here. In a table
    # of the other kind its addend is in the place too.
    hidden = '__attribute__((visibility("hidden"))) '
    b.so("libplain.so", f"{hidden}int seven = 7; {hidden}int *at = &seven; int sum(void) {{ return *at; }}", "-Wl,-z,norelro", crt=False)
    plain = (b.root / "libplain.so").read_bytes()
    word, place, tags = dynamic_section(plain)
    table = place(word(tags[7] + 8))
    offset, info, addend = (word(table + 8 * i) for i in range(3))
    if word(tags[8] + 8) != 24 or info != (8 if X86 else 1027):
        raise RuntimeError("one relative relocation was expected")
    for name, entry, changes in (("packed", (offset, 0, 0), ((7, 36, None), (8, 35, 8), (9, 37, 8))),
                                 ("places", (offset, info, 0), ((7, 17, None), (8, 18, 16), (9, 19, 16)))):
        data = bytearray(plain)
        struct.pack_into("<Q", data, place(offset), addend)
        struct.pack_into("<QQQ", data, table, *entry)
        for old, tag, value in changes:
            struct.pack_into("<Q", data, tags[old], tag)
            if value:
                struct.pack_into("<Q", data, tags[old] + 8, value)
        (b.root / f"lib{name}.so").write_bytes(data)
    b.exe(OPENER)
    return [(["./main", "./libplain.so", "./libpacked.so", "./libplaces.so"], {})]


def case_bind_now(b):
    # Each of the three ways to refuse late imports is enough.
    b.so("libboth.so", "int later(void); int call(void) { return later(); }", "-Wl,-z,now,--allow-shlib-undefined")
    both = (b.root / "libboth.so").read_bytes()
    word, _, tags = dynamic_section(both)
    old, flags, more = 24, 30, 0x6ffffffb
    if old in tags or word(tags[flags] + 8) != 8 or word(tags[more] + 8) != 1:
        raise RuntimeError("other flags were expected")
    for name, changes in {"tag": ((flags, old, 1), (more, more, 0)), "flags": ((more, more, 0),), "more": ((flags, flags, 0),),
                          "none": ((flags, flags, 0), (more, more, 0))}.items():
        data = bytearray(both)
        for tag, new, value in changes:
            struct.pack_into("<QQ", data, tags[tag], new, value)
        (b.root / f"lib{name}.so").write_bytes(data)
    b.exe("""int main(int c, char **v) { for (int i = 1; i < c; i++) { void *h = dlopen(v[i], RTLD_LAZY); say("%s %d %s", v[i], h != 0, why()); } return 0; }""")
    return [(["./main", *(f"./lib{n}.so" for n in ("both", "tag", "flags", "more", "none"))], {})]


def case_startup_state(b):
    # What a program finds when it starts: no old error, and its own name, also if the path says nothing.
    b.so("lib/libhere.so", WHO % "here")
    b.exe('const char *who(void); int main(void) { int e = errno; say("%d %s", e, who()); return 0; }', "-Wl,-rpath," + str(b.root / "lib"),
          libs=["lib/libhere.so"])
    b.exe('int main(void) { Dl_info i = {0}; dladdr(main, &i); say("%s", i.dli_fname); return 0; }', name="named")
    b.exe("""int main(int c, char **v) { char path[40], *own[] = {"shown", 0}, *none[] = {0}; int fd = open(v[1], O_RDONLY);
      sprintf(path, "/proc/self/fd/%d", fd); execve(path, own, none); say("%s", strerror(errno)); return 1; }""".replace(
          "int main", "#include <fcntl.h>\nint main"), name="launch")
    return [(["./main"], {"LD_LIBRARY_PATH": "ROOT/none"}), (["./named"], {}), (["./launch", "./named"], {})]


def case_bases(b):
    # Where the objects of the start are, and what they are called.
    code = """static void show(const char *s, void *p) { Dl_info i = {0}; int r = dladdr(p, &i);
      say("%s %d %s %d", s, r, r ? i.dli_fname : "", r && !memcmp(i.dli_fbase, "\177ELF", 4)); }
      static int cb(struct dl_phdr_info *i, size_t n, void *d) { say("[%s] %zu", i->dlpi_name, i->dlpi_tls_modid); return 0; }
      int main(void) { show("main", main); show("code", dlsym(RTLD_DEFAULT, "printf")); show("data", stdout); dl_iterate_phdr(cb, 0); return 0; }"""
    b.exe(code)
    b.exe(code, "-fno-pie", "-no-pie", name="fixed")
    # The address of the path is zero, so the C library keeps the name that it gave itself.
    b.exe(code, name="nameless")
    elf = Elf((b.root / "nameless").read_bytes())
    (b.root / "nameless").write_bytes(bytes(elf.change(PT_INTERP, vaddr=0).data))
    return [(["./main"], {}), (["./fixed"], {}), (["./nameless"], {}), (["./interpreter", "./main"], {})]


def case_small_tls(b):
    # Thread data of one byte, and the last block of the start for a library that comes later.
    b.exe("""_Thread_local char only = 'q'; int main(void) { say("%c", only); return 0; }""", "-ftls-model=local-exec")
    b.so("libv.so", "__thread int v = 5; int *at(void) { return &v; }")
    b.so("libuse.so", "extern __thread int v; int get(void) { return v; }", "-ftls-model=initial-exec", libs=["libv.so"])
    b.exe("""int *at(void); int main(void) { *at() += 1; void *h = dlopen("./libuse.so", RTLD_NOW); int (*f)(void) = h ? dlsym(h, "get") : 0;
      say("%d %s", f ? f() : -1, why()); return 0; }""", "-Wl,-rpath,$ORIGIN", name="last", libs=["libv.so"])
    return [(["./main"], {}), (["./last"], {})]


def case_protections(b):
    # What may be done with the pages of a library after its relocations.
    b.so("libsealed.so", "int x; int *const sealed[1024] = {[0 ... 1023] = &x}; void *middle(void) { return (void *)(sealed + 512); }")
    b.so("libtext.so", 'int x; __asm__(".text\\n.balign 8\\n.globl inside\\ninside: .quad x\\n"); extern int *inside; '
         "void *middle(void) { return &inside; }", "-Wl,-z,notext")
    b.exe("""int main(int c, char **v) { for (int i = 1; i < c; i++) { char l[600], r[5] = ""; unsigned long from, to; void *h = dlopen(v[i], RTLD_NOW);
      void *(*f)(void) = h ? dlsym(h, "middle") : 0; if (!f) { say("%s", why()); continue; } FILE *m = fopen("/proc/self/maps", "r");
      while (fgets(l, sizeof l, m)) { char now[5]; if (sscanf(l, "%lx-%lx %4s", &from, &to, now) == 3 && from <= (unsigned long)f() && (unsigned long)f() < to) strcpy(r, now); }
      fclose(m); say("%s %s %d", v[i], r, **(int **)f()); } return 0; }""")
    return [(["./main", "./libsealed.so", "./libtext.so"], {})]


def case_descriptors_closed(b):
    # No way out of dlopen keeps the file open.
    b.so("d/libone.so", "int one(void) { return 1; }")
    b.so("libneeds.so", "int none(void); int two(void) { return none(); }", "-Wl,-z,now,--allow-shlib-undefined")
    (b.root / "libtext.so").write_text("not an object" * 90)
    b.exe("""static int next(void) { int fd = dup(1); close(fd); return fd; } int main(int c, char **v) { int before = next();
      for (int i = 1; i < c; i++) { void *h = dlopen(v[i], RTLD_NOW); say("%s %d %d %s", v[i], h != 0, next() - before, why()); } return 0; }""")
    return [(["./main", "./d/libone.so", "d/../d/libone.so", "libone.so", "./libneeds.so", "./libtext.so", "./d"], {"LD_LIBRARY_PATH": "ROOT/d"})]


def case_forgotten_memory(b):
    # What a refused library had is given back once, and what was never its own is not.
    count = 400
    b.so("libblocks.so", "extern int nowhere; int *at = &nowhere; " + "".join(f"__thread int t{i};" for i in range(count))
         + "long sum(void) { return 0" + "".join(f" + (long)&t{i}" for i in range(count)) + "; }", DESCRIPTORS, "-Wl,--allow-shlib-undefined")
    b.so("gone/libgone.so", "int gone(void) { return 1; }")
    needs = "int gone(void); int go(void) { return gone(); }"
    b.so("libshort.so", needs, "-Wl,-rpath,/nowhere", libs=["gone/libgone.so"])
    b.so("liblong.so", needs, "-Wl,-rpath,$ORIGIN/" + "x" * 9000, libs=["gone/libgone.so"])
    (b.root / "gone/libgone.so").unlink()
    b.exe("""static long pages(void) { long n = 0; FILE *f = fopen("/proc/self/statm", "r"); if (fscanf(f, "%ld", &n) != 1) _exit(9); fclose(f); return n * sysconf(_SC_PAGESIZE); }
      int main(int c, char **v) { for (int i = 1; i < c; i++) { long before = 0; int good = 0; for (int k = 0; k < 300; k++) { if (k == 20) before = pages();
      good += dlopen(v[i], RTLD_NOW) != 0; if (!k) say("%s", why()); } say("%s %d %d", v[i], good, pages() - before > 1 << 20); } return 0; }""")
    return [(["./main", "./libblocks.so", "./libshort.so", "./liblong.so"], {})]


def case_no_memory(b):
    # There is no memory for the program headers.
    b.so("libgood.so", "int good(void) { return 1; }")
    elf = Elf((b.root / "libgood.so").read_bytes())
    (b.root / "libmany.so").write_bytes(bytes(elf.moved(extra=0xffff - elf.get("phnum")).data))
    b.exe("""#include <sys/resource.h>
      int main(void) { long n = 0; FILE *f = fopen("/proc/self/statm", "r"); say("%d", fscanf(f, "%ld", &n)); fclose(f);
      struct rlimit now, less; getrlimit(RLIMIT_AS, &now); less = now; less.rlim_cur = n * sysconf(_SC_PAGESIZE) + (1 << 20); setrlimit(RLIMIT_AS, &less);
      void *h = dlopen("./libmany.so", RTLD_NOW); setrlimit(RLIMIT_AS, &now); say("%d %s", h != 0, why());
      h = dlopen("./libmany.so", RTLD_NOW); say("%d %s", h != 0, why()); return 0; }""")


def case_waiting(b):
    # While a load waits for its file, the list of objects belongs to it, and dladdr waits too.
    # So does pthread_create, and the thread that asks is there before.
    b.exe("""#include <fcntl.h>
      #include <sys/stat.h>
      #include <sys/syscall.h>
      static volatile int thread, go, answered; static void *load(void *p) { thread = gettid(); void *h = dlopen("./pipe", RTLD_NOW); return (void *)(long)(h != 0); }
      static void *ask(void *p) { Dl_info i; while (!go) usleep(1000); int r = dladdr(stdout, &i); answered = 1; return (void *)(long)r; }
      static int opening(void) { char n[60], l[200] = ""; sprintf(n, "/proc/self/task/%d/syscall", thread); FILE *f = fopen(n, "r"); if (!f) _exit(9);
        fgets(l, sizeof l, f); fclose(f); return l[0] >= '0' && l[0] <= '9' && atoi(l) != SYS_futex && atoi(l) != SYS_gettid; }
      int main(void) { pthread_t a, q; void *r; mkfifo("pipe", 0600); pthread_create(&q, 0, ask, 0); pthread_create(&a, 0, load, 0);
      while (!thread || !opening()) usleep(1000); go = 1; usleep(200000); say("answered %d", answered); close(open("pipe", O_WRONLY)); pthread_join(a, &r); say("loaded %ld", (long)r);
      pthread_join(q, &r); say("found %ld", (long)r); return 0; }""")


def case_listed_nowhere(b):
    # musl reads the name of the interpreter where the header says that it is, and dies.
    b.exe("int main(void) { return 0; }", "-fno-pie", "-no-pie", name="fixed")
    elf = Elf((b.root / "fixed").read_bytes())
    (b.root / "fixed").write_bytes(bytes(elf.change(PT_INTERP, vaddr=-1).data))
    return [(["/bin/sh", "-c", "./interpreter --list ./fixed 2>&1; echo $?"], {}, "./interpreter: ./fixed: Not a valid dynamic program\n1\n")]


def case_list_library(b):
    # A library has no entry point, and still its libraries can be listed.
    b.so("libleaf.so", "int leaf(void) { return 1; }")
    b.so("libtop.so", "int leaf(void); int top(void) { return leaf(); }", "-Wl,-rpath,$ORIGIN", libs=["libleaf.so"])
    b.so("libopen.so", "int nowhere(void); int leaf(void); int go(void) { return nowhere() + leaf(); }",
         "-Wl,-rpath,$ORIGIN,-z,now,--allow-shlib-undefined", libs=["libleaf.so"])
    b.so("libentry.so", "int leaf(void); int start(void) { return leaf(); }", "-Wl,-rpath,$ORIGIN,-e,start", libs=["libleaf.so"])
    b.so("liblost.so", "int leaf(void); int go(void) { return leaf(); }", libs=["libleaf.so"])
    (b.root / "ldd").symlink_to("interpreter")
    names = ["leaf", "top", "open", "entry", "lost"]
    return [([*how, f"./lib{n}.so"], {}) for n in names for how in (["./ldd"], ["./interpreter", "--list"])]


OWN_MALLOC = """
#include <malloc.h>
static char pool[1 << 20] __attribute__((aligned(16))); static size_t used; static int calls, foreign;
void *malloc(size_t n) { calls++; size_t *p = (void *)(pool + used); used += (n + 47) & -16; *p = n; memset(p + 2, 0xA5, n); return p + 2; }
void free(void *p) { if (p && ((char *)p < pool || (char *)p >= pool + sizeof pool)) foreign++; }
void *calloc(size_t n, size_t m) { void *p = malloc(n * m); memset(p, 0, n * m); return p; }
void *realloc(void *p, size_t n) { void *q = malloc(n); if (p) { size_t o = ((size_t *)p)[-2]; memcpy(q, p, o < n ? o : n); } return q; }
"""


def case_malloc_replaced(b):
    # The linker's own memory never comes from, or goes to, the program's malloc.
    b.so("libt.so", "__thread int v = 3; int *get(void) { return &v; }", "-Wl,-rpath,$ORIGIN/${ORIGIN}:/none")
    b.so("libbad.so", "int nowhere(void); extern int gone; int go(void) { return nowhere() + gone; }", "-Wl,--allow-shlib-undefined")
    b.exe(OWN_MALLOC + """
      static void at(const char *s) { static char l[600]; char *e = dlerror(); int c = calls; calls = 0;
        snprintf(l, sizeof l, "%s: %s; calls %d foreign %d\\n", s, e ? e : "(none)", c, foreign); write(1, l, strlen(l)); calls = 0; }
      static void *t(void *p) { dlsym(RTLD_DEFAULT, "absent_in_thread"); at("thread"); dlopen("./none2.so", 2); return 0; }
      int main(void) { pthread_t a; char name[300]; at("start"); void *h = dlopen("./libt.so", RTLD_NOW); at("load");
      int *(*f)(void) = dlsym(h, "get"); at("sym"); int v = *f(); at("tls");
      dlopen("./none.so", RTLD_NOW); at("absent"); dlopen("./libbad.so", RTLD_NOW); at("symbols");
      dlsym(h, "nothing"); at("dlsym"); dlsym(h, "one"); dlsym(h, "two"); at("twice"); dlclose(&a); at("close");
      memset(name, 'x', 299); name[299] = 0; dlsym(h, name); at("long"); dlinfo(h, 99, 0); at("info");
      dlopen("./libbad.so", RTLD_LAZY); at("lazy"); pthread_create(&a, 0, t, 0); pthread_join(a, 0); at("joined"); return v - 3; }""", "-rdynamic")
    # malloc itself asks the linker for the next one.
    b.so("libwrap.so", """static void *(*next)(size_t); static int in, deep; void *malloc(size_t n) { if (in) { deep++; return 0; }
      if (!next) { in = 1; next = dlsym(RTLD_NEXT, "malloc"); dlsym(RTLD_NEXT, "no_such"); dlopen("./none.so", 2); in = 0; } return next(n); }
      int depth(void) { return deep; }""")
    b.exe('int depth(void); int main(void) { char *p = malloc(10); say("%d %d %s", p != 0, depth(), why()); return 0; }',
          "-Wl,-rpath,$ORIGIN", name="wrapped", libs=["libwrap.so"])
    return [(["./main"], {}), (["./wrapped"], {})]


def case_vdso(b):
    # No dladdr here: musl finds nothing where the kernel put this object
    # between two segments of another one, which differs from run to run.
    name = "__vdso_clock_gettime" if X86 else "__kernel_clock_gettime"
    b.exe("""static int cb(struct dl_phdr_info *i, size_t n, void *d) { say("%s %d", i->dlpi_name, i->dlpi_phnum > 0); return 0; }
      int main(void) { void *h = dlopen("linux-gate.so.1", 2), *f; say("%d %s", h != 0, why()); struct link_map *m;
      say("default %d", dlsym(RTLD_DEFAULT, "NAME") != 0); dlerror(); dl_iterate_phdr(cb, 0); if (!h) return 0;
      f = dlsym(h, "NAME"); say("%d %s", f != 0, why()); say("%d", dlsym(h, "printf") != 0); say("%s", why());
      dlinfo(h, RTLD_DI_LINKMAP, &m); say("%s", m->l_name);
      say("%d", dlclose(h)); return 0; }""".replace("NAME", name))
    b.exe("int main(void) { return 0; }", name="listed")
    return [(["./main"], {}), (["./interpreter", "./main"], {}), (["./interpreter", "--list", "./listed"], {})]


def case_secure(b):
    """A program with the right of another group does not trust its environment."""
    groups = [g for g in os.getgroups() if g != os.getgid()]
    for place in ("env", "good"):
        b.so(f"{place}/libw.so", WHO % place)
    b.so("pre.so", '__attribute__((constructor)) static void c(void) { say("preloaded"); }')
    # Only the path of libmid itself leads there.
    b.so("good/more/libdeep.so", "int deep(void) { return 6; }")
    b.so("good/libmid.so", "int deep(void); int mid(void) { return deep(); }", "-Wl,-rpath,$ORIGIN/more", libs=["good/more/libdeep.so"])
    more = """void *h = dlopen("libw.so", 2); say("bare %d %s", h != 0, why()); h = dlopen(getenv("AT"), 2);
      say("mid %d %s", h != 0, why()); say("%d %d", getegid() != getgid(), getenv("LD_LIBRARY_PATH") != 0); return 0; }"""
    b.exe('const char *who(void); int main(void) { say("%s", who());' + more, "-Wl,-rpath," + str(b.root / "good"), libs=["good/libw.so"])
    b.exe('const char *who(void); int main(void) { say("%s", who());' + more, "-Wl,-rpath,$ORIGIN/good", name="origin", libs=["good/libw.so"])
    runs = []
    for name in ("main", "origin"):
        file = b.root / name
        plain = b.root / (name + "-plain")
        plain.write_bytes(file.read_bytes())
        plain.chmod(0o755)
        if groups:
            os.chown(file, -1, groups[0])
            file.chmod(0o2755)
        env = {"LD_LIBRARY_PATH": "ROOT/env", "LD_PRELOAD": "ROOT/pre.so", "AT": "ROOT/good/libmid.so"}
        runs += [([f"./{name}{end}"], env) for end in ("", "-plain")]
        runs += [([f"./{name}{end}"], {"AT": "good/libmid.so"}) for end in ("", "-plain")]
    return runs


def case_cycles(b):
    # Two libraries that need each other, loaded late and with missing names.
    b.so("libq.so", tagged("q", "int qf(void) { return 5; }"))
    b.so("libp.so", tagged("p", "int qf(void); int pf(void) { return qf() + 1; }"), libs=["libq.so"])
    b.so("libq.so", tagged("q", "int pf(void); int qf(void) { return 5; } int qp(void) { return pf(); }"), libs=["libp.so"])
    b.so("stub/libself.so", "int stub;")
    b.so("libself.so", tagged("self", "int self(void) { return 2; }"), "-Wl,--no-as-needed", libs=["stub/libself.so"])
    b.exe("""int main(int c, char **v) { for (int i = 1; i < c; i++) { void *h = dlopen(v[i], RTLD_NOW); say("%s %d %s", v[i], h != 0, why());
      int (*f)(void) = h ? dlsym(h, "qp") : 0; if (f) say("%d", f()); dlerror(); } struct link_map *m; dlinfo(dlopen(0, 1), 2, &m);
      for (; m; m = m->l_next) say("[%s]", m->l_name); return 0; }""")
    env = {"LD_LIBRARY_PATH": "ROOT"}
    return [(["./main", "libp.so", "libself.so"], env), (["./main", "libself.so", "libq.so", "libp.so"], env)]


def case_names(b):
    good = b.so("libgood.so", "int good(void) { return 1; }").read_bytes()
    for size in (254, 255):
        (b.root / ("n" * size)).write_bytes(good + b"x" * (size == 254))
    (b.root / "d/libgood.so").mkdir(parents=True)
    (b.root / "closed").mkdir()
    (b.root / "closed/libgood.so").write_bytes(good)
    (b.root / "closed").chmod(0)
    (b.root / "unread").mkdir()
    (b.root / "unread/libgood.so").write_bytes(good)
    (b.root / "unread/libgood.so").chmod(0)
    (b.root / "loop").mkdir()
    (b.root / "loop/libgood.so").symlink_to("libgood.so")
    (b.root / "junk").mkdir()
    (b.root / "junk/libgood.so").write_bytes(b"junk")
    b.exe("""int main(int c, char **v) { char n[300]; for (int k = 254; k < 258; k++) { memset(n, 'n', k); n[k] = 0; errno = 0;
      void *h = dlopen(n, 2); say("%d %d %d", k, h != 0, h != 0 && dlsym(h, "good") != 0); char *e = dlerror(); say("%s", e ? strrchr(e, ':') : "-"); }
      for (int i = 1; i < c; i++) { errno = 0; void *h = dlopen(v[i], 2); say("%s %d %s", v[i], h != 0, why()); } return 0; }""")
    names = ["libgood.so", "./d/libgood.so", "libc.so", "libc.so.6", "libm-1.so", "libm.", "libc", "libc.", "libpthread.so.0",
             "libpthreads.so", "librt.so.1", "libdl.so.2", "libutil.so", "libcrypt.so.1", "libxnet.so", "libresolv.so.2", "lib", "libx.",
             "/libc.so", "x/../libgood.so"]
    paths = ["ROOT", "", "ROOT/d:ROOT", "ROOT/closed:ROOT", "ROOT/unread:ROOT", "ROOT/loop:ROOT", "ROOT/junk:ROOT", "ROOT/main/x:ROOT",
             "\n:ROOT\n", "ROOT/" + "l" * 256 + ":ROOT", "ROOT" + "/." * 2100 + ":ROOT", ".", "./"]
    runs = [(["./main", *(names if i == 0 else names[:1])], {"LD_LIBRARY_PATH": path}) for i, path in enumerate(paths)]
    (b.root / "sys/lib").mkdir(parents=True)
    (b.root / "sys/etc").mkdir()
    (b.root / "sys/lib/libsys.so").write_bytes(good)
    (b.root / f"sys/etc/ld-musl-{platform.machine()}.path").mkdir()
    return runs + [(["ROOT/sys/lib/ld.so", "./main", "libsys.so", "libc.so"], {})]


def case_symbol_kinds(b):
    b.so("libk.so", """__asm__(".text\\n.balign 4\\n.globl u_obj,n_fun,z_fun,ifun,abs_one,abs_zero,comm\\n.weak w_fun\\n"
      ".type u_obj,%gnu_unique_object\\n.size u_obj,4\\nu_obj: .long 7\\nn_fun: .long 8\\n.type z_fun,%function\\nz_fun: .long 9\\n"
      ".type w_fun,%function\\nw_fun: .long 10\\n.size w_fun,4\\n.type ifun,%gnu_indirect_function\\nifun: .long 11\\n"
      ".protected prot\\n.globl prot\\n.type prot,%object\\nprot: .long 12\\n.size prot,4\\n"
      ".globl hid\\n.hidden hid\\nhid: .long 13\\nabs_one = 1\\nabs_zero = 0\\n"
      ".section .tbss,\\"awT\\",%nobits\\n.globl tz\\n.type tz,%object\\ntz: .zero 4\\n.size tz,4\\n.globl tn\\n.type tn,%tls_object\\ntn: .zero 4\\n.size tn,4\\n.text\\n");""")
    b.so("libstrong.so", "int w_fun_strong(void) { return 2; } int w_fun(void) { return 20; }")
    b.exe("""int main(void) { void *h = dlopen("./libk.so", RTLD_NOW | RTLD_GLOBAL), *s = dlopen("./libstrong.so", RTLD_NOW | RTLD_GLOBAL); if (!h) say("%s", why());
      const char *n[] = {"u_obj", "n_fun", "z_fun", "w_fun", "ifun", "prot", "hid", "abs_one", "abs_zero", "", "tz", "tn", "_DYNAMIC", "_end", 0};
      for (int i = 0; n[i]; i++) for (int k = 0; k < 2; k++) { void *p = dlsym(k ? RTLD_DEFAULT : h, n[i]); Dl_info d = {0};
        int r = p && dladdr(p, &d); say("%s %d %d %s %s", n[i], p != 0, r, r && d.dli_sname ? d.dli_sname : "-", why()); }
      say("%d", dlsym(RTLD_DEFAULT, "w_fun") == dlsym(h, "w_fun")); return 0; }""")


def case_interposition(b):
    b.so("libone.so", """int common(void) { return 1; } int ask1(void) { return common(); } int data = 100, *at1 = &data; __attribute__((weak)) int soft(void) { return 1; }
      __attribute__((visibility("protected"))) int mine(void) { return 1; } int askmine1(void) { return mine(); }""")
    b.so("libtwo.so", """int common(void) { return 2; } int ask2(void) { return common(); } int data = 200, *at2 = &data; int soft(void) { return 2; }
      __attribute__((visibility("protected"))) int mine(void) { return 2; } int askmine2(void) { return mine(); }
      static int wrap(void) { int (*n)(void) = dlsym(RTLD_NEXT, "common"); return n ? n() : -1; } int next2(void) { return wrap(); }""")
    b.so("liblate.so", """int common(void) { return 3; } int asklate(void) { return common(); } int only(void) { return 33; } extern int absent(void) __attribute__((weak));
      int nextlate(void) { int (*n)(void) = dlsym(RTLD_NEXT, "common"); return n ? n() : -1; } int weakly(void) { return absent ? 1 : 0; }
      int late_default(void) { return dlsym(RTLD_DEFAULT, "only") != 0; }""")
    b.so("libuser.so", "extern int only(void) __attribute__((weak)); int user(void) { return only ? only() : -1; }")
    b.exe("""int ask1(void), ask2(void), soft(void), askmine1(void), askmine2(void), mine(void), next2(void); extern int data, *at1, *at2;
      static int call(void *h, const char *n) { int (*f)(void) = dlsym(h, n); dlerror(); return f ? f() : -9; }
      int main(void) { say("%d %d %d %d %d %d %d", ask1(), ask2(), soft(), askmine1(), askmine2(), mine(), next2()); say("%d %d %d", data, at1 == &data, at2 == &data);
      void *h = dlopen("./liblate.so", RTLD_NOW); say("%d %d %d %d", call(h, "asklate"), call(h, "nextlate"), call(h, "weakly"), call(h, "late_default"));
      void *u = dlopen("./libuser.so", RTLD_NOW); say("%d", call(u, "user")); dlopen("./liblate.so", RTLD_NOLOAD | RTLD_GLOBAL);
      say("%d %d %d", call(u, "user"), call(h, "late_default"), call(RTLD_DEFAULT, "common"));
      say("%d %d", call(RTLD_NEXT, "ask1"), call(RTLD_NEXT, "main")); return 0; }""", "-Wl,-rpath,$ORIGIN", libs=["libone.so", "libtwo.so"])
    b.exe("""extern int data, *at1, *at2; int soft(void); int main(void) { say("%d %d %d %d", data, at1 == &data, at2 == &data, soft()); return 0; }""",
          "-fno-pie", "-no-pie", "-Wl,-rpath,$ORIGIN", name="copied", libs=["libtwo.so", "libone.so"])
    return [(["./main"], {}), (["./copied"], {}), (["./copied"], {"LD_PRELOAD": "ROOT/libone.so"}), (["./main"], {"LD_PRELOAD": "ROOT/liblate.so"})]


def case_debugger(b):
    b.so("liba.so", "int a;")
    b.so("libbad.so", "int nowhere(void); int go(void) { return nowhere(); }", "-Wl,-z,now,--allow-shlib-undefined")
    b.exe("""extern ElfW(Dyn) _DYNAMIC[]; extern struct r_debug *_dl_debug_addr;
      static void show(struct r_debug *r) { int n = 0; for (struct link_map *m = r->r_map, *q = 0; m; q = m, m = m->l_next) { say("[%s] %d %d", m->l_name, m->l_prev == q, m->l_ld != 0); n++; }
        say("%d %d %d %d", n, r->r_version, r->r_state, r->r_brk != 0); }
      int main(void) { struct r_debug *r = 0; for (ElfW(Dyn) *d = _DYNAMIC; d->d_tag; d++) if (d->d_tag == DT_DEBUG) r = (void *)d->d_un.d_ptr;
      say("%d", r == _dl_debug_addr); show(r); dlopen("./liba.so", 2); show(r); dlopen("./libbad.so", 2); show(r); dlopen("./none.so", 2); show(r); return 0; }""")
    return [(["./main"], {}), (["./interpreter", "./main"], {})]


def case_early(b):
    # What constructors and destructors may do before and after main.
    b.so("libplug.so", tagged("plug", "__thread int pt = 4; int *pg(void) { return &pt; }"))
    b.so("libe1.so", """__attribute__((constructor)) static void c(void) { void *h = dlopen("./libplug.so", RTLD_NOW); int *(*g)(void) = dlsym(h, "pg");
      say("+e1 %d", *g()); pid_t p = fork(); int s; if (!p) { dlopen("./libplug.so", 2); _exit(3); } waitpid(p, &s, 0); say("child %d", WEXITSTATUS(s)); }
      __attribute__((destructor)) static void d(void) { say("-e1"); }""")
    b.so("libe2.so", """static void *t(void *p) { void *h = dlopen("./libplug.so", 2); say("t %d", h != 0); return 0; }
      __attribute__((constructor)) static void c(void) { pthread_t a; pthread_create(&a, 0, t, 0); pthread_join(a, 0); say("+e2"); }
      __attribute__((destructor)) static void d(void) { say("-e2"); if (getenv("AGAIN")) _exit(6); }""")
    code = """static void gone(void) { say("atexit"); if (getenv("LATE")) dlopen("./libplug.so", 2); } int main(void) { atexit(gone); say("main"); if (getenv("THREAD")) pthread_exit(0); return 2; }
      __attribute__((constructor)) static void c(void) { say("+main"); } __attribute__((destructor)) static void d(void) { say("-main"); }"""
    b.exe(code, "-Wl,-rpath,$ORIGIN,--no-as-needed", libs=["libe1.so"])
    b.exe(code, "-Wl,-rpath,$ORIGIN,--no-as-needed", name="two", libs=["libe2.so"])
    b.exe(code, name="alone")
    return [(["./main"], {}), (["./two"], {}), (["./two"], {"AGAIN": "1"}), (["./alone"], {"LATE": "1"}), (["./main"], {"THREAD": "1"})]


def case_stack_sources(b):
    # Which objects raise the size of new stacks.
    code = """static void *t(void *p) { pthread_attr_t a; size_t n; pthread_getattr_np(pthread_self(), &a); pthread_attr_getstacksize(&a, &n); return (void *)n; }
      int main(int c, char **v) { pthread_t a; pthread_attr_t d; size_t n; void *r; for (int i = 1; i < c; i++) dlopen(v[i], 2);
      pthread_getattr_default_np(&d); pthread_attr_getstacksize(&d, &n); pthread_create(&a, 0, t, 0); pthread_join(a, &r); say("%zu %zu", n, (size_t)r >> 12); return 0; }"""
    runs = []
    sizes = (0, 1, 65536, 131071, 131072, 135168, 200000, 1 << 20, (8 << 20) - 1, 8 << 20, (8 << 20) + 1, 1 << 32)
    for i, size in enumerate(sizes):
        b.exe(code, name=f"x{i}")
        elf = Elf((b.root / f"x{i}").read_bytes())
        elf.change(0x6474e551, memsz=size)
        (b.root / f"x{i}").write_bytes(bytes(elf.data))
        b.so(f"l{i}.so", f"int v{i};")
        elf = Elf((b.root / f"l{i}.so").read_bytes())
        elf.change(0x6474e551, memsz=size)
        (b.root / f"l{i}.so").write_bytes(bytes(elf.data))
        runs += [([f"./x{i}"], {}), (["./x0"], {"LD_PRELOAD": f"ROOT/l{i}.so"}), (["./x0", f"./l{i}.so"], {})]
    b.exe(code, "-Wl,-rpath,$ORIGIN,--no-as-needed", name="dep", libs=["l7.so", "l6.so"])
    return [*runs, (["./dep"], {}), (["./x7"], {"LD_PRELOAD": "ROOT/l6.so"}), (["./x6"], {"LD_PRELOAD": "ROOT/l7.so"})]


def case_huge_tls(b):
    # More thread memory than there is: the program is named, not the linker.
    b.exe("__thread char big[64]; int main(int c, char **v) { say(\"%d\", big[c]); return 0; }", "-ftls-model=initial-exec")
    b.exe("__thread char big[64]; int nowhere(void); int main(int c, char **v) { return big[c] + nowhere(); }", "-Wl,--allow-shlib-undefined,--unresolved-symbols=ignore-all", name="open")
    for name in ("main", "open"):
        elf = Elf((b.root / name).read_bytes())
        elf.change(PT_TLS, memsz=1 << 46)
        (b.root / name).write_bytes(bytes(elf.data))
    return [(["./main"], {}), (["./interpreter", "./main"], {}), (["./interpreter", "--argv0", "other", "./main"], {}), (["./open"], {}),
            (["./interpreter", "--list", "./main"], {})]


def case_large_tls(b):
    for bits in (12, 16, 21, 22):
        b.so(f"liba{bits}.so", f"__attribute__((aligned({1 << bits}))) __thread int v = {bits}; int get(void) {{ return (uintptr_t)&v % {1 << bits} == 0 ? v : -1; }}",
             DESCRIPTORS)
    b.so("libbig.so", "__thread char big[600u << 20]; int get(void) { return ++big[599u << 20]; }", DESCRIPTORS)
    b.exe("""static int (*f)(void); static void *t(void *p) { say("%d", f()); return 0; } int main(int c, char **v) { pthread_t a;
      for (int i = 1; i < c; i++) { void *h = dlopen(v[i], 2); say("%s %d %s", v[i], h != 0, why()); if (!h) continue; f = dlsym(h, "get"); t(0);
        if (pthread_create(&a, 0, t, 0)) say("no thread"); else pthread_join(a, 0); } return 0; }""")
    b.exe("""__attribute__((aligned(65536))) __thread int v = 3; __thread int w = 4; static void *t(void *p) { say("%d %d %d", (int)((uintptr_t)&v % 65536), v, w); return 0; }
      int main(void) { pthread_t a; t(0); pthread_create(&a, 0, t, 0); pthread_join(a, 0); return 0; }""", name="aligned")
    return [(["./aligned"], {}), *((["./main", f"./{n}.so"], {}) for n in ("liba12", "liba16", "liba21", "liba22", "libbig"))]


def case_errors_in_threads(b):
    b.exe("""static sem_t s1, s2; static void *t(void *p) { say("%s", why()); dlopen("./t.so", 2); sem_post(&s1); sem_wait(&s2); say("%s", why()); say("%s", why());
      for (int i = 0; i < 50; i++) dlsym(RTLD_DEFAULT, "again"); return 0; }
      int main(void) { pthread_t a; sem_init(&s1, 0, 0); sem_init(&s2, 0, 0); dlopen("./m.so", 2); for (int i = 0; i < 20; i++) { pthread_create(&a, 0, t, 0); sem_wait(&s1);
      if (!i) say("%s", why()); sem_post(&s2); pthread_join(a, 0); if (i == 0) dlopen("./m2.so", 2); } char *e = dlerror(); say("%s %d", e, dlerror() == 0); say("%s", e);
      errno = 7; dlsym(RTLD_DEFAULT, "printf"); say("%d %s", errno, why()); return 0; }""")


def case_link_variants(b):
    """Files as other linkers and tools lay them out."""
    code = """#include <math.h>
      extern int shared[]; int shared_sum(void); static int zero[70000], some[9] = {[8] = 6}; __thread int tv = 2;
      int main(int c, char **v) { say("%d %d %d %d %s", zero[69999], some[8], tv, shared_sum() + shared[3], v[0]); return 0; }"""
    lib = "int shared[5000] = {1, 2, 3, 4}; int zero[9000]; int shared_sum(void) { int s = 0; for (int i = 0; i < 9000; i++) s += zero[i] + (i < 5000 ? shared[i] : 0); return s; }"
    layouts = {"none": [], "p4k": ["-Wl,-z,max-page-size=4096,-z,common-page-size=4096"], "p2m": ["-Wl,-z,max-page-size=2097152"],
               "nosep": ["-Wl,-z,noseparate-code"], "sep": ["-Wl,-z,separate-code"], "norel": ["-Wl,-z,norelro"], "now": ["-Wl,-z,now"],
               "strip": ["-s"], "text": ["-Wl,-Ttext-segment=0x7000000"], "sysv": ["-Wl,--hash-style=sysv"], "gc": ["-Wl,--gc-sections,-O2,--sort-common"],
               "combreloc": ["-Wl,-z,nocombreloc"], "nodyn": ["-Wl,-z,nodelete,-z,initfirst,-z,origin,-z,nodlopen"], "bsym": ["-Wl,-Bsymbolic"], "group": ["-Wl,-Bgroup"],
               "omag": ["-Wl,-z,noseparate-code,-z,max-page-size=65536,-z,common-page-size=65536"], "textrel": ["-Wl,-z,notext"], "global": ["-Wl,-z,global"]}
    runs = []
    for tool in ("bfd", "gold", "lld", "mold"):
        if tool != "bfd" and not shutil.which("ld." + tool):
            b.left.append(f"no linker {tool}")
            continue
        for name, flags in layouts.items():
            for kind, extra in (("pie", []), ("fixed", ["-fno-pie", "-no-pie"])):
                if kind == "fixed" and name == "text":
                    flags = ["-Wl,-Ttext-segment=0x800000"]
                place = f"{tool}-{name}-{kind}"
                try:
                    b.so(f"{place}/libs.so", lib, "-fuse-ld=" + tool, *flags)
                    b.exe(code, "-fuse-ld=" + tool, *flags, *extra, "-Wl,-rpath,$ORIGIN", name=f"{place}/main", libs=[f"{place}/libs.so"])
                except RuntimeError:
                    b.left.append(place)
                    continue
                runs += [([f"{place}/main"], {}), (["./interpreter", f"{place}/main"], {})]
    return runs
