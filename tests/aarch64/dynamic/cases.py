"""Programs for run.py. A case builds files and returns its (argv, env) runs.
A run with a third item is for velc alone and says what it prints: musl's
answer there depends on the memory next to its own.
"""
import platform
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
            (["./main"], {"LD_LIBRARY_PATH": "ROOT/main"}), (["./main"], {"LD_LIBRARY_PATH": "/" + "x" * 600})]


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
    b.exe("""int main(int c, char **v) { void *h = dlopen(v[1], RTLD_NOW); say("%d", h != 0);
        say("%d", h == dlopen(v[1], RTLD_NOW)); say("close %d", dlclose(h)); return 0; }""")
    return [(["./main", "./libouter.so"], {}), (["./main", "./libleave.so"], {})]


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
    b.exe(LIMIT + """int main(void) { char n[32]; pthread_t t[4]; sem_init(&go, 0, 0); sem_init(&done, 0, 0);
      for (int i = 0; i < 4; i++) { pthread_create(t + i, 0, use, 0); sem_wait(&done); }
      for (int i = 0; i < 40; i++) { if (i % 8 == 1) say("%d %s", !!dlopen("m/broken.so", RTLD_NOW), why());
        sprintf(n, "m/lib%d.so", i); void *h = dlopen(n, RTLD_NOW); if (!h) say("%s", why());
        sprintf(n, "get%d", i); at[i] = dlsym(h, n); }
      count = 40; limit(65536); wait_for(t, 4); return 0; }""", name="many")
    b.exe(LIMIT + """static void *spin(void *p) { for (int i = 0; i < 300; i++) { pthread_t x;
        if (pthread_create(&x, 0, use, 0)) _exit(3); sem_post(&go); pthread_join(x, 0); } return 0; }
      int main(void) { char n[32]; pthread_t t[4]; sem_init(&go, 0, 0); sem_init(&done, 0, 0);
      for (int i = 0; i < 4; i++) pthread_create(t + i, 0, spin, 0);
      for (int i = 0; i < 40; i++) { sprintf(n, "m/lib%d.so", i); void *h = dlopen(n, RTLD_NOW); if (!h) say("%s", why());
        sprintf(n, "get%d", i); at[i] = dlsym(h, n); __atomic_store_n(&count, i + 1, __ATOMIC_SEQ_CST); usleep(500); }
      for (int i = 0; i < 4; i++) pthread_join(t[i], 0); long s = 0; for (int i = 0; i < 40; i++) s += *at[i]();
      say("%ld", s); return 0; }""", name="race")
    return [(["./main"], {}), (["./many"], {}), (["./race"], {})]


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
    b.so("libneeds.so", "extern int supplied(void) __attribute__((weak)); int later(void); extern int datum;"
         "int call(void) { return later(); } int *data(void) { return &datum; } int plain(void) { return 1; }",
         "-Wl,-z,lazy,--allow-shlib-undefined")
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


PT_LOAD, PT_DYNAMIC, PT_TLS = 1, 2, 7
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


def case_fork(b):
    b.so("libf.so", "__thread int t = 6; int *g(void) { return &t; }")
    b.so("libe.so", "int e(void) { return 8; }")
    b.exe("""static volatile int stop; static void *churn(void *p) { while (!stop) dlopen("./libf.so", RTLD_NOW); return 0; }
      int main(void) { pthread_t a; int good = 0, s; pthread_create(&a, 0, churn, 0);
      for (int i = 0; i < 60; i++) { pid_t p = fork(); if (!p) { alarm(5); void *h = dlopen("./libe.so", RTLD_NOW);
        int (*e)(void) = h ? dlsym(h, "e") : 0; int *(*g)(void) = dlsym(dlopen("./libf.so", RTLD_NOW), "g");
        _exit(e && e() == 8 && *g() == 6 ? 0 : 1); } waitpid(p, &s, 0); good += s == 0; }
      stop = 1; pthread_join(a, 0); say("%d", good); return 0; }""")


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
